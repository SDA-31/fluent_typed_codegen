//! Package metadata locating translation sources for generation.
use crate::{ConfigError, ConfigField, configuration::string_field, paths};
use std::path::{Path, PathBuf};
use toml_edit::DocumentMut;

/// A package-relative filesystem path locating the catalog configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
	/// TOML path relative to the consuming Cargo package; `..` can locate shared sources.
	/// For example, `assets/localizations/localization.toml`.
	pub manifest: PathBuf,
}

impl Settings {
	/// Read `[package.metadata.localization]`; unknown fields are ignored.
	/// No list of languages is required.
	///
	/// # Errors
	/// Rejects invalid TOML, missing or invalid `manifest`, and nonportable or absolute paths.
	/// Language settings belong to `localization.toml`, not Cargo metadata.
	///
	/// ```
	/// use fluent_typed_codegen::Settings;
	/// let settings = Settings::from_manifest(r#"
	/// [package.metadata.localization]
	/// manifest = "assets/localizations/localization.toml"
	/// "#)?;
	/// assert_eq!(settings.manifest.to_str(), Some("assets/localizations/localization.toml"));
	/// # Ok::<(), fluent_typed_codegen::ConfigError>(())
	/// ```
	pub fn from_manifest(source: &str) -> Result<Self, ConfigError> {
		let document = source
			.parse::<DocumentMut>()
			.map_err(|source| ConfigError::Toml {
				source: Box::new(source),
			})?;
		let table = document
			.get("package")
			.and_then(|item| item.get("metadata"))
			.and_then(|item| item.get("localization"))
			.and_then(|item| item.as_table())
			.ok_or(ConfigError::MissingLocalizationTable)?;

		if table.contains_key("catalog") {
			return Err(ConfigError::RemovedCatalog);
		}

		let settings = Self {
			manifest: string_field(table, ConfigField::Manifest)?.into(),
		};

		settings.validate()?;

		Ok(settings)
	}

	pub(super) fn validate(&self) -> Result<(), ConfigError> {
		paths::validate_catalog(&self.manifest)
	}

	pub(super) fn manifest_path(&self, package: &Path) -> PathBuf {
		package.join(&self.manifest)
	}
}
