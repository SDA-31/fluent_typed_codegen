use super::{Fixture, configuration, settings};
use crate::{BuildError, ConfigError, ConfigField, FieldError, generate};
use std::fs;

#[test]
fn cargo_output_must_stay_inside_the_build_directory() {
	let fixture = Fixture::new();
	let root = &fixture.0;
	let options = crate::CatalogBuildOptions::default();
	assert_eq!(options.cargo_output(root, None).unwrap(), *root);

	for path in [
		"",
		".",
		"..",
		"../external",
		"a/../b",
		"/tmp",
		"C:/texts",
		"a\nb",
		"modules/ui",
		"translations.rs",
		"adapter.rs/subdir",
	] {
		let error = options
			.clone()
			.with_output_directory(path)
			.cargo_output(root, Some("adapter.rs"))
			.unwrap_err();
		assert!(
			error.to_string().contains("with_output_directory"),
			"{error}"
		);
	}

	let nested = std::path::Path::new("app").join("texts");
	let output = options
		.with_output_directory(&nested)
		.cargo_output(root, None)
		.unwrap();
	assert_eq!(output, root.join(nested));
	assert!(!output.exists());
}

#[cfg(unix)]
#[test]
fn cargo_output_rejects_symlinks_before_creating_directories() {
	let fixture = Fixture::new();
	let outside = Fixture::new();
	let link = fixture.0.join("link");
	std::os::unix::fs::symlink(&outside.0, &link).unwrap();

	let error = crate::CatalogBuildOptions::default()
		.with_output_directory("link/texts")
		.cargo_output(&fixture.0, None)
		.unwrap_err();
	assert!(matches!(error, BuildError::Symlink { path } if path == link));
	assert!(!outside.0.join("texts").exists());
}

#[test]
fn cargo_entry_points_track_the_selected_directory_and_extension() {
	use super::{super::pipeline::generate_inner, TestExtension};

	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	let root = fixture.0.join("out");
	let options = crate::CatalogBuildOptions::default().with_output_directory("app/texts");
	let entry = root.join("custom_adapter.rs");
	let nested = root.join("app/texts/custom_adapter.rs");
	let build = |extension| generate_inner(&fixture.0, &root, &settings, &options, extension);

	build(Some(&TestExtension)).unwrap();
	assert!(
		fs::read_to_string(&nested)
			.unwrap()
			.contains("CUSTOM_ADAPTER")
	);
	assert!(fs::read_to_string(&entry).unwrap().starts_with("include!("));
	assert!(!root.join("modules").exists());
	assert!(!root.join("prepared").exists());
	assert!(!root.join("inputs").exists());

	build(None).unwrap();
	assert!(!entry.exists());
	assert!(!nested.exists());

	build(Some(&TestExtension)).unwrap();
	fs::write(&entry, "edited by hand").unwrap();
	build(None).unwrap();
	assert_eq!(fs::read_to_string(entry).unwrap(), "edited by hand");
	assert!(!nested.exists());
}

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

	fixture.write(
		"data/strings/localization.toml",
		&format!("{source}translations-directory = '.'\n"),
	);
	generate(&fixture.0, &output, &settings).unwrap();
	let metadata = fs::read_to_string(output.join("locale_modules.rs")).unwrap();
	assert!(metadata.contains("pub const DEFAULT_LANGUAGE: &str = \"de\";"));
	assert!(metadata.contains("pub const TRANSLATIONS_DIRECTORY: &str = \".\";"));
	assert!(metadata.contains("ui/menu.ftl"));
	let api = fs::read_to_string(output.join("translations.rs")).unwrap();
	assert!(api.contains("pub struct Menu"));
}

#[test]
fn removed_directory_key_leaves_generated_files_untouched() {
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
	let error = generate(&fixture.0, &output, &settings).unwrap_err();

	assert!(matches!(
		error,
		BuildError::Config {
			source: ConfigError::RemovedLanguagesDirectory,
			..
		}
	));
	assert_eq!(
		fs::read_to_string(output.join("translations.rs")).unwrap(),
		current
	);
	assert_eq!(
		fs::read_to_string(output.join("locale_modules.rs")).unwrap(),
		current_metadata
	);
}
