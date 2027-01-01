//! Overrides for one generation. The manifest remains the source of catalog policy.
use crate::{BuildError, CatalogConfig, ConfigField, configuration::identifier, paths};
use fluent_typed::LintLevel;
use std::path::{Path, PathBuf};

/// Configure one invocation of [`crate::build_with_options`].
///
/// Defaults read no files. At generation time the manifest selects the directory
/// and startup locale unless overridden here. Repeated calls use the last value.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct CatalogBuildOptions {
	pub(crate) startup_language: Option<String>,
	pub(crate) translations_directory: Option<PathBuf>,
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
