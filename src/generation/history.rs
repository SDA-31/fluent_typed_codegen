//! The last successful build owns only its own prepared, staged and generated modules.
use crate::{BuildError, IoOperation, build_io, discovery::CatalogSources, upstream};
use std::{
	collections::{BTreeMap, BTreeSet, hash_map::DefaultHasher},
	fs,
	hash::{Hash, Hasher},
	io,
	path::{Path, PathBuf},
};

const STATE: &str = ".fluent-typed-codegen.json";
const VERSION: u8 = 2;

type Parents = BTreeMap<String, Option<String>>;
type Files = BTreeMap<String, u64>;
type ExtensionFile = Option<(String, u64)>;
type Stored = (u8, PathBuf, Parents, Files, ExtensionFile);

pub(super) fn valid_extension(filename: &str) -> bool {
	filename.len() > 3
		&& filename.ends_with(".rs")
		&& !filename.contains(['/', '\\', '#', ':', '\0'])
		&& !matches!(filename, "translations.rs" | "locale_modules.rs")
}

/// Deletion rights from the last successful run and the complete set of current targets.
pub(super) struct Plan<'a> {
	output: &'a Path,
	catalog: PathBuf,
	parents: Parents,
	previous: Option<(Parents, Files)>,
	current: BTreeSet<String>,
	written: BTreeSet<String>,
	extension: Option<String>,
	insensitive: bool,
}

impl<'a> Plan<'a> {
	pub(super) fn prepare(
		output: &'a Path,
		sources: &CatalogSources,
		extension: Option<&str>,
	) -> Result<Self, BuildError> {
		let mut paths = BTreeSet::new();
		let inputs = upstream::input_root(sources);
		for module in &sources.modules {
			let locale = &module.language;
			let path = &module.path;
			let stem = path.strip_suffix(".ftl").unwrap();
			paths.insert(format!("prepared/{locale}/{path}"));
			paths.insert(format!("{inputs}/{stem}/{locale}/module.ftl"));
			paths.insert(format!("modules/{stem}/translations.ftl"));
			paths.insert(format!("modules/{stem}/translations.rs"));
		}
		Self::new(output, &sources.catalog, &sources.parents, paths, extension)
	}

	pub(super) fn entry_points(
		root: &'a Path,
		sources: &CatalogSources,
		extension: Option<&str>,
	) -> Result<Self, BuildError> {
		Self::new(
			root,
			&sources.catalog,
			&sources.parents,
			BTreeSet::new(),
			extension,
		)
	}

	fn new(
		output: &'a Path,
		catalog: &Path,
		parents: &Parents,
		mut current: BTreeSet<String>,
		extension: Option<&str>,
	) -> Result<Self, BuildError> {
		let state = build_io::destination(output, STATE)?;
		let previous = previous(&state, catalog)?;
		let insensitive = build_io::case_insensitive(output)?;
		let mut seen = BTreeSet::new();
		let mut check = |name: &str| {
			build_io::destination(output, name)?;
			if !seen.insert(normalize(name, insensitive)) {
				return Err(BuildError::io(
					IoOperation::Metadata,
					&output.join(name),
					io::Error::new(io::ErrorKind::AlreadyExists, "duplicate output destination"),
				));
			}
			Ok(())
		};
		for name in ["translations.rs", "locale_modules.rs"] {
			check(name)?;
		}
		for name in &current {
			check(name)?;
		}
		if let Some(name) = extension {
			check(name)?;
			current.insert(name.to_owned());
		}
		if let Some((_, owned)) = &previous {
			for name in owned.keys() {
				build_io::destination(output, name)?;
			}
		}
		Ok(Self {
			output,
			catalog: catalog.into(),
			parents: parents.clone(),
			previous,
			current,
			written: BTreeSet::new(),
			extension: extension.map(str::to_owned),
			insensitive,
		})
	}

	pub(super) fn write(&mut self, name: &str, bytes: impl AsRef<[u8]>) -> Result<(), BuildError> {
		if build_io::replace(self.output, name, bytes.as_ref())? {
			self.written.insert(name.to_owned());
		}
		Ok(())
	}

	pub(super) fn record_inputs(&mut self, written: BTreeSet<String>) {
		self.written.extend(written);
	}

	pub(super) fn finish(self) -> Result<Vec<String>, BuildError> {
		let state = build_io::destination(self.output, STATE)?;
		let mut warnings = Vec::new();
		let mut owned = Files::new();
		if let Some((previous, files)) = self.previous {
			for (locale, current) in &self.parents {
				let Some(old) = previous.get(locale) else {
					continue;
				};
				if old != current {
					warnings.push(format!(
						"{locale}: direct parent changed from {} to {}",
						old.as_deref().unwrap_or("(none)"),
						current.as_deref().unwrap_or("(none)")
					));
				}
			}
			owned = files;
		}
		let mut files = Files::new();
		let mut extension = None;
		let mut targets = BTreeSet::new();
		let old_names: BTreeMap<_, _> = owned
			.keys()
			.map(|old| (normalize(old, self.insensitive), old))
			.collect();
		for relative in self.current {
			let path = build_io::destination(self.output, &relative)?;
			let bytes = build_io::read(&path)?;
			let hash = fingerprint(&relative, &bytes);
			targets.insert(normalize(&relative, self.insensitive));
			let known = old_names
				.get(&normalize(&relative, self.insensitive))
				.is_some_and(|old| owned[*old] == fingerprint(old, &bytes));
			if self.written.contains(&relative) || known {
				if Some(&relative) == self.extension.as_ref() {
					extension = Some((relative, hash));
				} else {
					files.insert(relative, hash);
				}
			}
		}
		let bytes = serde_json::to_vec(&(VERSION, self.catalog, self.parents, files, extension))
			.map_err(|e| BuildError::io(IoOperation::Write, &state, e.into()))?;
		for (name, expected) in owned {
			if !targets.contains(&normalize(&name, self.insensitive))
				&& !["translations.rs", "locale_modules.rs"]
					.iter()
					.any(|root| normalize(&name, self.insensitive) == *root)
			{
				remove_obsolete(self.output, &name, expected)?;
			}
		}
		build_io::replace(self.output, STATE, &bytes)?;
		Ok(warnings)
	}
}

fn normalize(path: &str, insensitive: bool) -> String {
	if insensitive {
		path.to_lowercase()
	} else {
		path.to_owned()
	}
}

#[cfg(test)]
fn update(
	output: &Path,
	catalog: &Path,
	parents: &Parents,
	paths: BTreeSet<String>,
) -> Result<Vec<String>, BuildError> {
	let mut plan = Plan::new(output, catalog, parents, paths.clone(), None)?;
	plan.written = paths;
	plan.finish()
}

fn previous(path: &Path, catalog: &Path) -> Result<Option<(Parents, Files)>, BuildError> {
	let Some(bytes) = build_io::read_output(path)? else {
		return Ok(None);
	};
	let (owner, parents, mut files, extension) = match serde_json::from_slice::<Stored>(&bytes) {
		Ok((VERSION, owner, parents, files, extension)) => (owner, parents, files, extension),
		_ => match serde_json::from_slice::<(u8, PathBuf, Parents, Files)>(&bytes) {
			Ok((1, owner, parents, files)) => (owner, parents, files, None),
			_ => return Ok(None),
		},
	};
	if owner != catalog
		|| parents.iter().any(|(locale, parent)| {
			!valid_component(locale)
				|| parent
					.as_ref()
					.is_some_and(|tag| !parents.contains_key(tag))
		})
		|| files.keys().any(|path| !managed(path, &parents))
	{
		return Ok(None);
	}
	if let Some((name, hash)) = extension {
		if !valid_extension(&name) {
			return Ok(None);
		}
		files.insert(name, hash);
	}
	Ok(Some((parents, files)))
}

/// Only the three generator-owned layouts are eligible for removal. Restrict
/// each component to the portable characters admitted by the module tree.
fn managed(relative: &str, parents: &Parents) -> bool {
	let parts = relative.split('/').collect::<Vec<_>>();

	match parts.as_slice() {
		["prepared", locale, groups @ .., leaf] => {
			parents.contains_key(*locale)
				&& groups.iter().all(|part| valid_component(part))
				&& leaf.strip_suffix(".ftl").is_some_and(valid_component)
		}
		["modules", stem @ .., "translations.rs" | "translations.ftl"] => {
			!stem.is_empty() && stem.iter().all(|part| valid_component(part))
		}
		["inputs", hash, stem @ .., locale, "module.ftl"] => {
			hash.len() == 16
				&& hash.bytes().all(|byte| byte.is_ascii_hexdigit())
				&& !stem.is_empty()
				&& stem.iter().all(|part| valid_component(part))
				&& parents.contains_key(*locale)
		}
		_ => false,
	}
}

fn valid_component(name: &str) -> bool {
	!name.is_empty()
		&& name
			.bytes()
			.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// Detect a changed or replaced file at an old path before deleting anything.
/// Final writes always compare the full bytes, independent of this fingerprint.
fn fingerprint(path: &str, bytes: &[u8]) -> u64 {
	let mut hasher = DefaultHasher::new();
	(path, bytes).hash(&mut hasher);
	hasher.finish()
}

fn remove_obsolete(output: &Path, relative: &str, expected: u64) -> Result<(), BuildError> {
	let path = build_io::output_path(output, relative)?;
	let Some(bytes) = build_io::read_output(&path)? else {
		return Ok(());
	};

	if fingerprint(relative, &bytes) != expected {
		return Ok(());
	}

	fs::remove_file(&path).map_err(|error| BuildError::io(IoOperation::Write, &path, error))?;

	// Only empty parents can disappear. Never recurse into unrelated files.
	for parent in path.ancestors().skip(1).take_while(|dir| *dir != output) {
		match fs::remove_dir(parent) {
			Ok(()) => {}
			Err(error) if error.kind() == io::ErrorKind::DirectoryNotEmpty => break,
			Err(error) => return Err(BuildError::io(IoOperation::Write, parent, error)),
		}
	}

	Ok(())
}

#[cfg(test)]
#[path = "tests/history.rs"]
mod tests;
