use crate::CatalogConfig;
use crate::generation::parents::resolve;
use std::collections::BTreeSet;

fn directories(tags: &[&str]) -> BTreeSet<String> {
	tags.iter().map(|tag| (*tag).to_owned()).collect()
}

#[test]
fn parents_merge_declarations_with_directories_without_changing_the_manifest() {
	let original =
		"source-language = 'en'\ndefault-language = 'es-MX'\ntranslations-directory = 'ftl'\n";
	let config = CatalogConfig::parse(original).unwrap();
	let toml = format!("{original}extra = 'ignored'\n[locales.es]\n[locales.es-MX]");
	assert_eq!(CatalogConfig::parse(&toml).unwrap(), config);

	let folders = directories(&["en", "es"]);
	let links = resolve(&toml, &folders, None).unwrap();
	assert_eq!(links.len(), 3);
	assert_eq!(links["es-MX"].as_deref(), Some("es"));
	assert!(links["es"].is_none());
	assert!(links["en"].is_none());

	let complete = directories(&["en", "es", "es-MX"]);
	assert_eq!(links, resolve(original, &complete, None).unwrap());
}

#[test]
fn parents_validate_locale_tables_and_field_names_only_during_preparation() {
	let original =
		"translations-directory = '.'\nsource-language = 'en'\ndefault-language = 'en'\n";
	let config = CatalogConfig::parse(original).unwrap();
	let folders = directories(&["en"]);

	for (setting, field) in [
		("locales = []", "locales"),
		("locales.ru = 42", "locales.ru"),
		("locales.ru.parant = 'en'", "locales.ru.parant"),
		("locales.ru.inheritance = true", "locales.ru.inheritance"),
		("locales.ru.inheritance = 'ROOT'", "locales.ru.inheritance"),
		("locales.ru.inheritance = ''", "locales.ru.inheritance"),
		("locales.ru.parent = 1", "locales.ru.parent"),
		("locales.ru.parent = ' '", "locales.ru.parent"),
		(
			"locales.ru = {inheritance = 'root', parent = 'en'}",
			"locales.ru.parent",
		),
		("locales.ru.parent = 'en-US'", "locales.ru.parent"),
		("locales.ru.parent = 'ru'", "locales.ru.parent"),
		("locales.ru.parent = 'en-us'", "locales.ru.parent"),
		("[locales.ru-kz]", "locales.ru-kz"),
		(
			"[locales.und-variant1-variant2]",
			"locales.und-variant1-variant2",
		),
	] {
		let toml = format!("{original}{setting}");
		assert_eq!(CatalogConfig::parse(&toml).unwrap(), config);
		let error = resolve(&toml, &folders, None).unwrap_err();
		assert!(error.contains(field), "{setting}: {error}");
	}

	for field in ["source-language", "default-language"] {
		let toml = original.replace(&format!("{field} = 'en'"), &format!("{field} = 'EN'"));
		let error = resolve(&toml, &folders, None).unwrap_err();
		assert!(error.contains(field) && error.contains("en"), "{error}");
	}
}

#[test]
fn parents_respect_both_directions_of_each_inheritance_mode() {
	let folders = directories(&["en", "es", "es-MX", "es-419"]);

	for (mode, receives, offers) in [
		("automatic", Some("es"), "es-419"),
		("root", None, "es-419"),
		("explicit", None, "es"),
	] {
		let toml = format!("[locales.es-419]\ninheritance = '{mode}'");
		let links = resolve(&toml, &folders, None).unwrap();
		assert_eq!(links["es-419"].as_deref(), receives);
		assert_eq!(links["es-MX"].as_deref(), Some(offers));

		let pinned = format!("{toml}\n[locales.es-MX]\nparent = 'es-419'");
		let links = resolve(&pinned, &folders, None).unwrap();
		assert_eq!(links["es-MX"].as_deref(), Some("es-419"));
	}

	let pinned = "[locales.es-419]\ninheritance = 'explicit'\nparent = 'en'\n[locales.es-MX]\nparent = 'es-419'";
	let links = resolve(pinned, &folders, None).unwrap();
	assert_eq!(links["es-419"].as_deref(), Some("en"));
	assert_eq!(links["es-MX"].as_deref(), Some("es-419"));
}

#[test]
fn parents_check_the_entire_selected_chain_and_skip_unrelated_broken_links() {
	let folders = directories(&["ru", "ru-KZ", "es", "es-MX"]);

	for setting in ["parent = 'es-MX'", "parent = 'es'", "parent = 'fr'"] {
		let toml = format!("[locales.es]\n{setting}");
		let links = resolve(&toml, &folders, Some("ru-KZ")).unwrap();
		assert_eq!(links.len(), folders.len());
		assert_eq!(links["ru-KZ"].as_deref(), Some("ru"));

		for target in [None, Some("es"), Some("es-MX")] {
			let error = resolve(&toml, &folders, target).unwrap_err();
			assert!(error.contains("locales.es"), "{error}");
		}
	}

	let mixed = "[locales.ru]\nparent = 'ru-KZ'";
	let error = resolve(mixed, &folders, Some("ru-KZ")).unwrap_err();
	assert!(
		error.contains("locales.ru.parent") && error.contains("ru-KZ -> ru -> ru-KZ"),
		"{error}"
	);
	assert!(resolve("", &folders, Some("fr")).is_err());
	assert!(resolve("[invalid", &folders, Some("ru-KZ")).is_err());
}

#[test]
fn parents_use_the_first_icu_candidate_without_merging_project_identifiers() {
	let folders = directories(&[
		"zh",
		"zh-Hans",
		"zh-TW",
		"zh-Hant-TW",
		"zh-Hant",
		"hi-Latn-IN",
		"en-IN",
		"pt-AO",
		"pt-PT",
		"ru-RU",
		"ru-KZ",
		"und",
	]);
	let links = resolve("", &folders, None).unwrap();
	assert_eq!(links.len(), folders.len());
	assert_eq!(links["zh-Hans"].as_deref(), Some("zh"));
	assert_eq!(links["zh-Hant-TW"].as_deref(), Some("zh-TW"));
	assert_eq!(links["zh-TW"].as_deref(), Some("zh-Hant"));
	assert_eq!(links["hi-Latn-IN"].as_deref(), Some("en-IN"));
	assert_eq!(links["pt-AO"].as_deref(), Some("pt-PT"));

	for root in ["zh", "zh-Hant", "ru-KZ", "ru-RU", "und"] {
		assert!(links[root].is_none(), "{root}");
	}

	let unsupported = directories(&["und-variant1-variant2"]);
	let error = resolve("", &unsupported, None).unwrap_err();
	assert!(error.contains("und-variant1-variant2"), "{error}");
}

#[test]
fn catalog_configuration_is_real_strict_toml() {
	let source = "translations-directory = \"languages\"\nsource-language = \"en\"\ndefault-language = \"ru\"\n";
	let config = CatalogConfig::parse(source).unwrap();
	assert_eq!(config.translations_directory.to_str(), Some("languages"));
	assert_eq!(config.source_language, "en");
	assert_eq!(config.default_language, "ru");
	assert_eq!(
		CatalogConfig::parse(&format!("# comment\n{source}")).unwrap(),
		config
	);

	for invalid in [
		String::new(),
		"not a TOML file".into(),
		source.replace("source-language", "source-langauge"),
		source.replace("\"en\"", "7"),
		source.replace("\"ru\"", "\" \""),
		source.replace("\"languages\"", "\"../outside\""),
		source.replace("\"languages\"", "\"/absolute\""),
		source.replace("\"languages\"", "\"folder#label\""),
		source.replace("\"languages\"", "\"folder:source\""),
		source.replace("\"languages\"", "\"\""),
		source.replace("\"languages\"", "\" \""),
		source.replace("\"languages\"", "7"),
		source.replace("\"languages\"", "[]"),
	] {
		assert!(CatalogConfig::parse(&invalid).is_err(), "{invalid}");
	}
}

#[test]
fn catalog_directory_is_required() {
	let source = "source-language = 'en'\ndefault-language = 'es'\n";
	let error = CatalogConfig::parse(source).unwrap_err().to_string();

	assert!(error.contains("translations-directory = \".\""), "{error}");

	for path in [".", "translations"] {
		let config =
			CatalogConfig::parse(&format!("{source}translations-directory = '{path}'\n")).unwrap();
		assert_eq!(config.translations_directory, std::path::Path::new(path));
	}
}

#[test]
fn removed_directory_key_reports_which_setting_to_change() {
	use crate::ConfigError;

	let source = "source-language = 'en'\nlanguages-directory = '.'\n";
	let error = CatalogConfig::parse(source).unwrap_err();

	assert!(matches!(error, ConfigError::RemovedLanguagesDirectory));
	assert!(
		error
			.to_string()
			.contains("rename `languages-directory` to `translations-directory`")
	);

	for path in [".", "elsewhere"] {
		let error = CatalogConfig::parse(&format!("{source}translations-directory = '{path}'\n"))
			.unwrap_err();

		assert!(matches!(error, ConfigError::ConflictingDirectories));
		assert!(
			error
				.to_string()
				.contains("remove `languages-directory` and keep `translations-directory`")
		);
	}
}

#[test]
fn manifest_key_and_effective_options_are_checked_separately() {
	use crate::{CatalogBuildOptions, Settings, discovery::inspect};
	use std::fs;

	for fields in ["catalog='old.toml'", "catalog='a.toml'\nmanifest='a.toml'"] {
		let error = Settings::from_manifest(&format!("[package.metadata.localization]\n{fields}"))
			.unwrap_err();
		assert!(error.to_string().contains("manifest"), "{error}");
		assert!(error.to_string().contains("catalog"), "{error}");
	}

	let temp = tempfile::tempdir().unwrap();
	let file = temp.path().join("localization.toml");
	let config = "source-language='en'\ntranslations-directory='absent'\ndefault-language='de'\n[locales.es-MX]\nparent='es'\n";
	fs::write(&file, config).unwrap();

	for (language, title) in [("en", "Menu"), ("es", "Menú")] {
		let directory = temp.path().join("extra").join(language);
		fs::create_dir_all(&directory).unwrap();
		fs::write(directory.join("menu.ftl"), format!("title = {title}\n")).unwrap();
	}

	let base = CatalogBuildOptions::default()
		.with_translations_directory("../bad")
		.with_startup_language("es-mx");
	let options = base
		.clone()
		.with_startup_language("es-MX")
		.with_translations_directory("extra");
	let reverse = base
		.with_translations_directory("extra")
		.with_startup_language("es-MX");
	for choice in [&options, &reverse] {
		let sources = inspect(&file, None, None, choice).unwrap();
		assert_eq!(sources.configuration.default_language, "es-MX");
		assert_eq!(
			sources.configuration.translations_directory,
			std::path::Path::new("extra")
		);
		assert_eq!(sources.parents["es-MX"].as_deref(), Some("es"));
		assert_eq!(fs::read_to_string(&file).unwrap(), config);
	}

	for (bad, method) in [
		(
			options.clone().with_startup_language("es-mx"),
			"with_startup_language",
		),
		(
			options.clone().with_startup_language("fr"),
			"with_startup_language",
		),
		(
			options.clone().with_translations_directory("../bad"),
			"with_translations_directory",
		),
	] {
		let error = inspect(&file, None, None, &bad).err().unwrap().to_string();
		assert!(error.contains(method), "{error}");
	}

	for invalid in [
		config.replace("'de'", "'es-mx'"),
		config.replace("'absent'", "'../bad'"),
		config.replace("translations-directory", "missing"),
		config.replace("source-language", "missing"),
	] {
		fs::write(&file, invalid).unwrap();
		let error = inspect(&file, None, None, &options)
			.err()
			.unwrap()
			.to_string();
		assert!(error.contains("localization.toml"), "{error}");
	}
}
