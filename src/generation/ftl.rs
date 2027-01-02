//! Optional distribution files use the same validated bytes as selective embedding.
use crate::{BuildError, FtlOutputOptions, build_io, discovery::CatalogSources};
use proc_macro2::TokenStream;
use quote::quote;
use std::{
	fmt,
	path::{Path, PathBuf},
	rc::Rc,
};

// Upstream accepts a non-Clone callback. Copies of the same build share it.
#[derive(Clone)]
pub(crate) struct Output(Rc<FtlOutputOptions>);

impl Output {
	pub(crate) fn new(options: FtlOutputOptions) -> Self {
		Self(Rc::new(options))
	}

	fn path(&self) -> &str {
		match self.0.as_ref() {
			FtlOutputOptions::MultiFile {
				output_ftl_folder, ..
			} => output_ftl_folder,
			FtlOutputOptions::SingleFile {
				output_ftl_file, ..
			} => output_ftl_file,
			_ => "",
		}
	}

	fn per_locale(&self) -> bool {
		matches!(self.0.as_ref(), FtlOutputOptions::MultiFile { .. })
	}

	fn compressed(&self) -> bool {
		matches!(
			self.0.as_ref(),
			FtlOutputOptions::SingleFile {
				compressor: Some(_),
				..
			}
		)
	}
}

impl fmt::Debug for Output {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("FtlOutputOptions")
			.field("path", &self.path())
			.field("per_locale", &self.per_locale())
			.field("compressed", &self.compressed())
			.finish()
	}
}

impl PartialEq for Output {
	fn eq(&self, other: &Self) -> bool {
		Rc::ptr_eq(&self.0, &other.0)
			|| (!self.compressed()
				&& !other.compressed()
				&& self.per_locale() == other.per_locale()
				&& self.path() == other.path())
	}
}

impl Eq for Output {}

// Source modules are ordered by (language, logical path). Keep ranges in
// the generated API so two modules can both declare the same Fluent key.
pub(crate) fn accessor(sources: &CatalogSources) -> Option<TokenStream> {
	let output = sources.options.ftl_output.as_ref()?;
	let per_locale = output.per_locale();
	let mut previous = "";
	let mut offset = 0usize;

	let entries = sources.modules.iter().map(|module| {
		let language = &module.language;
		let path = &module.path;

		if per_locale && previous != language {
			offset = 0;
		}

		previous = language;
		let start = offset;
		offset += module.text.len();
		let end = offset;
		quote!(((#language, #path), #start..#end))
	});

	Some(quote! {
		/// Borrow one module from the FTL bundle produced by this build.
		///
		/// Supply the uncompressed bytes of the matching locale file or the
		/// combined file. Returns `None` for an unknown locale, an unknown
		/// module or a truncated slice. Use the module's checked constructor
		/// to validate the selected bytes.
		pub fn ftl_bytes<'a>(self, path: &str, bytes: &'a [u8]) -> ::std::option::Option<&'a [u8]> {
			type Entry = ((&'static str, &'static str), ::std::ops::Range<usize>);
			const RANGES: &[Entry] = &[#(#entries,)*];
			let key = (self.as_ref(), path);
			let index = RANGES.binary_search_by(|(entry, _)| entry.cmp(&key)).ok()?;
			bytes.get(RANGES[index].1.clone())
		}
	})
}

pub(super) struct Bundles {
	base: PathBuf,
	files: Vec<(String, std::ops::Range<usize>)>,
	compressed: Option<Vec<u8>>,
}

pub(super) fn prepare(
	package: &Path,
	output: &Path,
	sources: &CatalogSources,
) -> Result<Option<Bundles>, BuildError> {
	let Some(options) = &sources.options.ftl_output else {
		return Ok(None);
	};

	let requested = Path::new(options.path());
	let package_path = requested.strip_prefix(package).unwrap_or(requested);
	let package = build_io::canonicalize(package)?;
	let relative = package_path.strip_prefix(&package).unwrap_or(package_path);

	// Cargo can spell OUT_DIR without Windows' canonical verbatim prefix.
	let root = build_io::canonicalize(output)?;
	let (base, relative) = if let Ok(path) = requested
		.strip_prefix(output)
		.or_else(|_| requested.strip_prefix(&root))
	{
		(root.clone(), path)
	} else {
		(package, relative)
	};
	let input = build_io::canonicalize(&sources.root)?;
	let invalid = |message: &str| BuildError::Catalog {
		path: requested.into(),
		message: format!("with_ftl_output: {message}"),
	};
	let name = BuildError::utf8(relative)?;

	if name.is_empty()
		|| (!options.per_locale()
			&& (name.ends_with('/') || name.ends_with('\\') || name.ends_with("/.")))
		|| name.chars().any(char::is_control)
		|| name.contains(':')
		|| (!cfg!(windows) && name.contains('\\'))
	{
		return Err(invalid("expected an output path in the package"));
	}

	let target = build_io::output_path(&base, relative)?;

	if relative
		.components()
		.any(|part| part.as_os_str().eq_ignore_ascii_case(".git"))
	{
		return Err(invalid("cannot write to Git metadata"));
	}

	let reserved = sources
		.options
		.output_directory
		.as_ref()
		.map(|path| root.join(path));

	if base == root {
		let first = relative.iter().next().expect("nonempty output path");
		if [
			"modules",
			"inputs",
			"prepared",
			"contract-inputs",
			".fluent-typed-codegen.json",
		]
		.iter()
		.any(|name| first.eq_ignore_ascii_case(name))
			|| reserved.as_ref().is_some_and(|dir| target.starts_with(dir))
		{
			return Err(invalid("choose a dedicated output path in OUT_DIR"));
		}
	}

	let mut files = Vec::new();

	if options.per_locale() {
		let mut start = 0;

		for group in sources.modules.chunk_by(|a, b| a.language == b.language) {
			let end = start + group.len();
			let path = relative.join(format!("{}.ftl", group[0].language));
			files.push((BuildError::utf8(&path)?.to_owned(), start..end));
			start = end;
		}
	} else {
		if !options.compressed() && relative.extension().is_none_or(|s| s != "ftl") {
			return Err(invalid("expected a .ftl file"));
		}

		files.push((name.to_owned(), 0..sources.modules.len()));
	}

	for (name, _) in &files {
		let path = build_io::destination(&base, name)?;

		if path.starts_with(&input) || (base != root && path.starts_with(&root)) {
			return Err(invalid("output overlaps an input or build directory"));
		}

		if path.extension().is_none_or(|s| {
			["rs", "toml", "lock"]
				.iter()
				.any(|ext| s.eq_ignore_ascii_case(ext))
		}) {
			return Err(invalid("choose a dedicated bundle file"));
		}
	}

	let compressed = if let FtlOutputOptions::SingleFile {
		compressor: Some(compress),
		..
	} = options.0.as_ref()
	{
		let bytes = join(&sources.modules);
		Some(compress(bytes).map_err(|source| BuildError::Compression {
			path: target,
			source,
		})?)
	} else {
		None
	};

	Ok(Some(Bundles {
		base,
		files,
		compressed,
	}))
}

fn join(modules: &[crate::discovery::SourceModule]) -> Vec<u8> {
	let mut bytes = Vec::with_capacity(modules.iter().map(|module| module.text.len()).sum());

	for module in modules {
		bytes.extend_from_slice(module.text.as_bytes());
	}

	bytes
}

impl Bundles {
	pub(super) fn write(mut self, sources: &CatalogSources) -> Result<(), BuildError> {
		for (path, range) in self.files {
			let bytes = self
				.compressed
				.take()
				.unwrap_or_else(|| join(&sources.modules[range]));
			build_io::replace(&self.base, &path, &bytes)?;
			println!(
				"cargo::rerun-if-changed={}",
				self.base.join(&path).display()
			);
		}

		Ok(())
	}
}
