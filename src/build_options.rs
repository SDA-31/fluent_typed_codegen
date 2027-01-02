//! Overrides for one generation. The manifest remains the source of catalog policy.
use crate::generation::ftl::Output;
use crate::{BuildError, CatalogConfig, ConfigField, build_io, configuration::identifier, paths};
use fluent_typed::LintLevel;
use std::path::{Path, PathBuf};

/// Configure one invocation of [`crate::build_with_options`].
///
/// Defaults read no files. At generation time the manifest selects the input directory
/// and startup locale unless overridden here. Repeated calls use the last value.
///
/// Configure the build on the calling thread. Upstream compressors may capture
/// thread-local state, so this type is neither `Send` nor `Sync`. Clones share
/// the same compressor. Different callbacks compare unequal.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct CatalogBuildOptions {
	pub(crate) startup_language: Option<String>,
	pub(crate) translations_directory: Option<PathBuf>,
	pub(crate) output_directory: Option<PathBuf>,
	pub(crate) output_file_path: Option<PathBuf>,
	pub(crate) ftl_output: Option<Output>,
	pub(crate) prefix: String,
	pub(crate) descriptor_prefix: String,
	pub(crate) lint_level: LintLevel,
	pub(crate) bidi_isolation: bool,
}

impl Default for CatalogBuildOptions {
	fn default() -> Self {
		Self {
			startup_language: None,
			translations_directory: None,
			output_directory: None,
			output_file_path: None,
			ftl_output: None,
			prefix: "msg_".into(),
			descriptor_prefix: "dsc_".into(),
			lint_level: LintLevel::Strict,
			bidi_isolation: true,
		}
	}
}

impl CatalogBuildOptions {
	/// Select a compiled locale at startup. Type annotations still come from the source locale.
	pub fn with_startup_language(mut self, tag: impl Into<String>) -> Self {
		self.startup_language = Some(tag.into());
		self
	}

	/// Read FTL from this directory relative to the localization manifest.
	pub fn with_translations_directory(mut self, path: impl Into<PathBuf>) -> Self {
		self.translations_directory = Some(path.into());
		self
	}

	/// Place the generated catalog in a dedicated subdirectory of Cargo's `OUT_DIR`.
	///
	/// The default writes directly to `OUT_DIR`. The `translations!` macro
	/// and framework extensions keep their entry points in the root. They use
	/// `include!` to reach the new directory. Use [`Self::with_translations_directory`]
	/// to change where the generator reads FTL.
	///
	/// Use a relative path such as `"generated/texts"`. Empty paths, absolute
	/// paths, parent components and symbolic links are rejected at build time.
	/// Choose a directory separate from the default output files and folders.
	///
	/// ```no_run
	/// use fluent_typed_codegen::{CatalogBuildOptions, try_build_with_options};
	///
	/// fn main() -> Result<(), fluent_typed_codegen::BuildError> {
	///     let options = CatalogBuildOptions::default().with_output_directory("texts");
	///     try_build_with_options(options)
	/// }
	/// ```
	pub fn with_output_directory(mut self, path: impl Into<PathBuf>) -> Self {
		self.output_directory = Some(path.into());
		self
	}

	/// Write the complete Rust module to a file such as `src/l10n.rs`.
	///
	/// Declare it with `mod l10n;` in the application. The module contains the
	/// typed methods, descriptors and metadata. Cargo still prepares the FTL
	/// under `OUT_DIR` for `embed_manifest!`. Keep the build script in the package.
	/// Use [`Self::with_output_directory`] to group those build artifacts.
	///
	/// Paths are relative to the consuming package. Use a dedicated `.rs` file.
	/// An existing handwritten file or a symlink causes a build error.
	/// Without this option all generated Rust stays in `OUT_DIR`.
	///
	/// ```no_run
	/// use fluent_typed_codegen::{CatalogBuildOptions, build_with_options};
	///
	/// fn main() -> std::process::ExitCode {
	///     let options = CatalogBuildOptions::default().with_output_file_path("src/l10n.rs");
	///     build_with_options(options)
	/// }
	/// ```
	pub fn with_output_file_path(mut self, path: impl Into<PathBuf>) -> Self {
		self.output_file_path = Some(path.into());
		self
	}

	/// Write prepared translations to a file or one file per locale.
	///
	/// Use [`crate::FtlOutputOptions::multi_file`] for `gen/en.ftl`, `gen/es.ftl`,
	/// etc., or [`crate::FtlOutputOptions::single_file`] for a single bundle.
	/// The compressor in [`crate::FtlOutputOptions::single_compressed_file`]
	/// runs once on the complete bundle. Decompress it in the application
	/// before selecting a module with `locale.ftl_bytes(Hud::PATH, &bytes)`.
	///
	/// Use package-relative paths, or an absolute path under Cargo's
	/// `OUT_DIR` for per-profile bundles. Choose dedicated output files
	/// outside the input tree. Rebuilding replaces changed files. This
	/// option leaves `embed_manifest!` and the runtime asset paths unchanged.
	/// Without it, all prepared FTL stays in Cargo's build directory.
	///
	/// ```no_run
	/// use fluent_typed_codegen::{CatalogBuildOptions, FtlOutputOptions, build_with_options};
	///
	/// fn main() -> std::process::ExitCode {
	///     let options = CatalogBuildOptions::default()
	///         .with_ftl_output(FtlOutputOptions::multi_file("gen"));
	///     build_with_options(options)
	/// }
	/// ```
	pub fn with_ftl_output(mut self, output: crate::FtlOutputOptions) -> Self {
		self.ftl_output = Some(Output::new(output));
		self
	}

	/// Set the prefix for direct calls (default `msg_`).
	pub fn with_prefix(mut self, prefix: impl Into<String>) -> Self {
		self.prefix = prefix.into();
		self
	}

	/// Set the prefix for descriptor getters (default `dsc_`).
	pub fn with_descriptor_prefix(mut self, prefix: impl Into<String>) -> Self {
		self.descriptor_prefix = prefix.into();
		self
	}

	/// Allow an argument without a known type to accept a generic Fluent value.
	/// Invalid annotations remain errors.
	pub fn allow_untyped_arguments(mut self) -> Self {
		self.lint_level = LintLevel::Deny;
		self
	}

	/// Disable Unicode isolation marks around substitutions.
	pub fn without_bidi_isolation(mut self) -> Self {
		self.bidi_isolation = false;
		self
	}

	pub(crate) fn cargo_output(
		&self,
		root: &Path,
		extension: Option<&str>,
	) -> Result<PathBuf, BuildError> {
		let Some(relative) = &self.output_directory else {
			return Ok(root.to_owned());
		};

		let name = BuildError::utf8(relative)?;

		let invalid = || BuildError::Catalog {
			path: root.into(),
			message: format!(
				"with_output_directory({relative:?}): expected a relative subdirectory of OUT_DIR"
			),
		};

		if name.contains(':')
			|| (!cfg!(windows) && name.contains('\\'))
			|| name.chars().any(char::is_control)
		{
			return Err(invalid());
		}

		let path = build_io::output_path(root, relative).map_err(|error| match error {
			BuildError::Io { ref source, .. }
				if source.kind() == std::io::ErrorKind::InvalidInput =>
			{
				invalid()
			}
			other => other,
		})?;
		let first = relative.iter().next().ok_or_else(invalid)?;
		let reserved = [
			"translations.rs",
			"locale_modules.rs",
			".fluent-typed-codegen.json",
			"modules",
			"prepared",
			"inputs",
		];

		if reserved
			.into_iter()
			.chain(extension)
			.any(|entry| first.eq_ignore_ascii_case(entry))
		{
			return Err(BuildError::Catalog {
				path,
				message: format!("with_output_directory({relative:?}) overlaps a generated path"),
			});
		}

		Ok(path)
	}

	pub(crate) fn apply(&self, config: &mut CatalogConfig, path: &Path) -> Result<(), BuildError> {
		let error = |message| BuildError::Catalog {
			path: path.into(),
			message,
		};

		for (field, tag) in [
			("source-language", &config.source_language),
			("default-language", &config.default_language),
		] {
			identifier(tag, field).map_err(error)?;
		}

		for (method, prefix) in [
			("with_prefix", &self.prefix),
			("with_descriptor_prefix", &self.descriptor_prefix),
		] {
			if prefix.is_empty()
				|| prefix.starts_with("r#")
				|| prefix.trim() != prefix
				|| syn::parse_str::<syn::Ident>(&format!("{prefix}name")).is_err()
			{
				return Err(error(format!(
					"{method}({prefix:?}): invalid Rust identifier prefix"
				)));
			}
		}

		if let Some(directory) = &self.translations_directory {
			paths::validate_relative(directory, ConfigField::TranslationsDirectory).map_err(
				|reason| {
					error(format!(
						"with_translations_directory({directory:?}): {reason}"
					))
				},
			)?;
			config.translations_directory.clone_from(directory);
		}

		if let Some(tag) = &self.startup_language {
			identifier(tag, "with_startup_language").map_err(error)?;
			config.default_language.clone_from(tag);
		}

		Ok(())
	}
}
