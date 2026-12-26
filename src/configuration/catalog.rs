//! Build-time localization.toml input; runtime integrations own their transport.
#[cfg(any(feature = "build", feature = "manifest"))]
use crate::paths;
#[cfg(any(feature = "build", feature = "manifest"))]
use crate::{ConfigError, ConfigField, FieldError};
use std::path::PathBuf;
#[cfg(any(feature = "build", feature = "manifest"))]
use toml_edit::{DocumentMut, Table};

/// Contents of `localization.toml`, separate from Cargo's catalog path.
///
/// At build time, locale directories and optional `[locales.<tag>]` tables
/// define the available languages. Inheritance settings are build inputs only.
/// Changes to compiled languages, modules or typed message contracts require
/// regeneration. Runtime manifests may point to a different translation directory
/// with the same contracts. Compatible text edits can be loaded from files without
/// rebuilding; changing explicitly embedded translations requires a rebuild.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogConfig {
	/// Resolved `translations-directory`, relative to the configuration file.
	/// Defaults to `.`; `languages-directory` is accepted as a legacy TOML alias.
	pub languages_directory: PathBuf,
	/// Canonical locale code whose messages and annotations define the typed API.
	pub source_language: String,
	/// Startup locale emitted as `DEFAULT_LANGUAGE`. Omitting `default-language`
	/// in TOML uses `source-language`. Generated `Locale::default()` always selects the source.
	pub default_language: String,
}

#[cfg(any(feature = "build", feature = "manifest"))]
impl CatalogConfig {
	/// Parse shared TOML fields, ignoring build-only locale tables and unknown fields.
	///
	/// `source-language` is required. If you omit `default-language`, the startup
	/// locale matches the source. Both fields must be non-empty strings when present.
	///
	/// `translations-directory` is optional and defaults to `.` (locale folders
	/// beside the TOML). The legacy `languages-directory` key is also accepted;
	/// specifying both keys is an error, even when their values match.
	///
	/// # Errors
	/// Returns a diagnostic for invalid TOML, missing or invalid recognized fields,
	/// conflicting directory aliases, or unsafe directory paths. Existence,
	/// canonical locale spelling and module parity are checked by code generation.
	///
	/// ```
	/// use fluent_typed_codegen::CatalogConfig;
	/// let config = CatalogConfig::parse("source-language = 'en'")?;
	/// assert_eq!(config.default_language, "en");
	/// assert_eq!(config.languages_directory, std::path::Path::new("."));
	/// # Ok::<(), fluent_typed_codegen::ConfigError>(())
	/// ```
	pub fn parse(source: &str) -> Result<Self, ConfigError> {
		let document = parse_document(source)?;
		let table = document.as_table();
		let languages_directory = PathBuf::from(translations_directory(table)?);
		let source_language = string_field(table, ConfigField::SourceLanguage)?;
		let default_language = if table.contains_key(ConfigField::DefaultLanguage.as_ref()) {
			string_field(table, ConfigField::DefaultLanguage)?
		} else {
			source_language.clone()
		};

		paths::validate_relative(&languages_directory, ConfigField::TranslationsDirectory)?;

		Ok(Self {
			languages_directory,
			source_language,
			default_language,
		})
	}
}

#[cfg(any(feature = "build", feature = "manifest"))]
pub(super) fn parse_document(source: &str) -> Result<DocumentMut, ConfigError> {
	source.parse().map_err(|source| ConfigError::Toml {
		source: Box::new(source),
	})
}

#[cfg(any(feature = "build", feature = "manifest"))]
fn translations_directory(table: &Table) -> Result<String, ConfigError> {
	match (
		table.contains_key("translations-directory"),
		table.contains_key("languages-directory"),
	) {
		(true, true) => Err(ConfigError::ConflictingDirectories),
		(true, false) => string_field(table, ConfigField::TranslationsDirectory),
		(false, true) => string_field(table, ConfigField::LanguagesDirectory),
		(false, false) => Ok(".".into()),
	}
}

#[cfg(any(feature = "build", feature = "manifest"))]
pub(crate) fn string_field(table: &Table, field: ConfigField) -> Result<String, ConfigError> {
	let value = table.get(field.as_ref()).ok_or(ConfigError::InvalidField {
		field,
		reason: FieldError::Missing,
	})?;
	let text = value.as_str().ok_or(ConfigError::InvalidField {
		field,
		reason: FieldError::WrongType,
	})?;

	if text.trim().is_empty() {
		return Err(ConfigError::InvalidField {
			field,
			reason: FieldError::Empty,
		});
	}

	Ok(text.to_owned())
}
