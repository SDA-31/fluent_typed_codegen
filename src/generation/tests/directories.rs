use super::{Fixture, configuration, settings};
use crate::{BuildError, ConfigError, ConfigField, FieldError, generate};
use std::fs;

#[test]
fn sibling_locale_folders_require_an_explicit_directory() {
	let fixture = Fixture::new();
	let settings = settings();
	let output = fixture.0.join("target/generated");
	let source = "source-language = 'de'\n";

	for language in ["de", "fr"] {
		fixture.write(
			&format!("data/strings/{language}/ui/menu.ftl"),
			"title = Settings\n",
		);
	}

	fixture.write("data/strings/localization.toml", source);
	let error = generate(&fixture.0, &output, &settings).unwrap_err();

	assert!(matches!(
		error,
		BuildError::Config {
			source: ConfigError::InvalidField {
				field: ConfigField::TranslationsDirectory,
				reason: FieldError::Missing,
			},
			..
		}
	));
	assert!(!output.exists());

	for directory in [
		"translations-directory = '.'\n",
		"languages-directory = '.'\n",
	] {
		fixture.write(
			"data/strings/localization.toml",
			&format!("{source}{directory}"),
		);
		generate(&fixture.0, &output, &settings).unwrap();
		let metadata = fs::read_to_string(output.join("locale_modules.rs")).unwrap();
		assert!(metadata.contains("pub const DEFAULT_LANGUAGE: &str = \"de\";"));
		assert!(metadata.contains("pub const LANGUAGES_DIRECTORY: &str = \".\";"));
		assert!(metadata.contains("ui/menu.ftl"));
		let api = fs::read_to_string(output.join("translations.rs")).unwrap();
		assert!(api.contains("pub struct Menu"));
	}
}

#[test]
fn legacy_and_current_nested_directory_keys_generate_the_same_api() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	let output = fixture.0.join("target/generated");
	generate(&fixture.0, &output, &settings).unwrap();
	let current = fs::read_to_string(output.join("translations.rs")).unwrap();
	let current_metadata = fs::read_to_string(output.join("locale_modules.rs")).unwrap();

	fixture.write(
		"data/strings/localization.toml",
		&configuration().replace("translations-directory", "languages-directory"),
	);
	generate(&fixture.0, &output, &settings).unwrap();
	assert_eq!(
		fs::read_to_string(output.join("translations.rs")).unwrap(),
		current
	);
	assert_eq!(
		fs::read_to_string(output.join("locale_modules.rs")).unwrap(),
		current_metadata
	);
}
