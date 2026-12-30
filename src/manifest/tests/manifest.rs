use crate::{CatalogConfig, LocalizationManifest, ManifestError, PathOrigin};
use std::{borrow::Cow, path::Path};

#[cfg(any(feature = "build", feature = "manifest"))]
#[test]
fn only_an_omitted_default_language_uses_the_source_language() {
	use crate::{ConfigError, ConfigField, FieldError};

	let source = "translations-directory = '.'\nsource-language = 'pt-BR'";
	let implicit = CatalogConfig::parse(source).unwrap();
	let explicit = CatalogConfig::parse(&format!("{source}\ndefault-language = 'pt-BR'")).unwrap();

	assert_eq!(implicit.default_language, "pt-BR");
	assert_eq!(implicit, explicit);
	assert!(matches!(
		CatalogConfig::parse("translations-directory = '.'\ndefault-language = 'es'"),
		Err(ConfigError::InvalidField {
			field: ConfigField::SourceLanguage,
			reason: FieldError::Missing,
		})
	));

	for (value, expected) in [
		("''", FieldError::Empty),
		("' '", FieldError::Empty),
		("42", FieldError::WrongType),
	] {
		let toml = format!("{source}\ndefault-language = {value}");

		assert!(matches!(
			CatalogConfig::parse(&toml),
			Err(ConfigError::InvalidField {
				field: ConfigField::DefaultLanguage,
				reason,
			}) if reason == expected
		));
	}
}

#[cfg(any(feature = "build", feature = "manifest"))]
#[test]
fn catalog_configuration_ignores_extra_fields_and_validates_known_fields() {
	let source = "source-language = 'en'\ndefault-language = 'fr'\ntranslations-directory = 'texts'\nextra = { enabled = true }\nlocales = ['en', 'fr']\nrevision = 7\n";
	let config = CatalogConfig::parse(source).unwrap();
	assert_eq!(config.source_language, "en");
	assert_eq!(config.default_language, "fr");
	assert_eq!(config.translations_directory, Path::new("texts"));

	for (valid, invalid, field) in [
		(
			"source-language = 'en'",
			"source-language = 7",
			"source-language",
		),
		(
			"default-language = 'fr'",
			"default-language = ''",
			"default-language",
		),
		(
			"translations-directory = 'texts'",
			"translations-directory = false",
			"translations-directory",
		),
		(
			"translations-directory = 'texts'",
			"translations-directory = '../outside'",
			"translations-directory",
		),
		(
			"source-language = 'en'",
			"source-language-extra = 'en'",
			"source-language",
		),
	] {
		assert!(
			CatalogConfig::parse(&source.replace(valid, invalid))
				.unwrap_err()
				.to_string()
				.contains(field)
		);
	}

	assert!(CatalogConfig::parse(&format!("{source}broken = [")).is_err());
}

#[test]
fn identical_file_paths_keep_their_origin_when_cloned() {
	let config = CatalogConfig {
		translations_directory: ".".into(),
		source_language: "en".into(),
		default_language: "en".into(),
	};
	let path = "../shared/localization.toml";
	let package = LocalizationManifest::from_package(config.clone(), path).unwrap();
	let explicit = LocalizationManifest::from_config(config.clone(), path);

	assert_eq!(package.file_path(), Some(Path::new(path)));
	assert_eq!(package.file_path(), explicit.file_path());
	assert_eq!(package.clone().path_origin(), Some(PathOrigin::Package));
	assert_eq!(explicit.clone().path_origin(), Some(PathOrigin::Explicit));

	for invalid in ["", "/absolute/catalog.toml", "pack://catalog.toml"] {
		assert!(LocalizationManifest::from_package(config.clone(), invalid).is_err());
	}
}

#[test]
fn package_origin_requires_a_toml_filename_without_the_parser() {
	let config = CatalogConfig {
		translations_directory: ".".into(),
		source_language: "en".into(),
		default_language: "en".into(),
	};

	for path in [
		"assets",
		"assets/menu.ftl",
		"assets/menu.toml/",
		"assets/menu.toml/.",
	] {
		assert!(matches!(
			LocalizationManifest::from_package(config.clone(), path),
			Err(crate::ConfigError::InvalidPath {
				field: crate::ConfigField::Manifest,
				reason: crate::PathError::ExpectedToml,
				..
			})
		));
	}
}

#[test]
fn constant_manifest_shares_metadata_and_borrows_sorted_entries_without_an_index() {
	use std::sync::{
		LazyLock,
		atomic::{AtomicUsize, Ordering},
	};

	static INITIALIZATIONS: AtomicUsize = AtomicUsize::new(0);
	static FIRST: &[u8] = b"title = First\n";
	static LAST: &[u8] = b"title = Last\n";
	static CONFIG: LazyLock<CatalogConfig> = LazyLock::new(|| {
		INITIALIZATIONS.fetch_add(1, Ordering::Relaxed);
		CatalogConfig {
			translations_directory: "translations".into(),
			source_language: "en".into(),
			default_language: "fr".into(),
		}
	});
	static MODULES: [(&str, &str, &[u8]); 3] = [
		("en", "a.ftl", FIRST),
		("en", "z.ftl", b"title = Middle\n"),
		("fr", "z.ftl", LAST),
	];
	const MANIFEST: LocalizationManifest =
		LocalizationManifest::__embedded_static(&MODULES, &CONFIG);
	let manifest = MANIFEST;
	let cloned = manifest.clone();
	assert!(manifest.file_path().is_none());
	assert_eq!(manifest.path_origin(), None);
	assert_eq!(manifest.embedded_modules().unwrap().len(), 3);
	assert!(matches!(
		manifest.read("en", "a.ftl").unwrap(),
		Cow::Borrowed(bytes) if std::ptr::eq(bytes, FIRST)
	));
	assert!(std::ptr::eq(
		manifest.read("fr", "z.ftl").unwrap().as_ref(),
		LAST
	));
	let requested = cloned
		.read_modules("en", &["z.ftl", "a.ftl", "z.ftl"])
		.unwrap();
	assert_eq!(
		requested
			.iter()
			.map(|(path, _)| path.as_str())
			.collect::<Vec<_>>(),
		["z.ftl", "a.ftl", "z.ftl"]
	);

	for (locale, path) in [("de", "a.ftl"), ("en", "b.ftl"), ("fr", "a.ftl")] {
		assert!(matches!(
			manifest.read(locale, path),
			Err(ManifestError::MissingModule { .. })
		));
	}

	assert_eq!(INITIALIZATIONS.load(Ordering::Relaxed), 0);
	std::thread::scope(|threads| {
		for _ in 0..4 {
			threads.spawn(|| {
				let manifest = MANIFEST;
				assert_eq!(manifest.config().default_language, "fr");
			});
		}
	});

	assert_eq!(INITIALIZATIONS.load(Ordering::Relaxed), 1);
	assert!(std::ptr::eq(manifest.config(), cloned.config()));
	assert_eq!(manifest.config().source_language, "en");
	assert_eq!(
		manifest.config().translations_directory,
		Path::new("translations")
	);
}

#[test]
fn embedded_lookup_preserves_entry_and_request_order_without_copying_payloads() {
	const FIRST: &[u8] = b"title = First\n";
	let manifest = LocalizationManifest::__embedded((
		"en",
		"en",
		"translations",
		&[
			("fr", "z.ftl", b"title = French\n"),
			("en", "z.ftl", FIRST),
			("en", "a.ftl", b"title = A\n"),
			("en", "z.ftl", b"title = Duplicate\n"),
		],
	));
	let cloned = manifest.clone();
	let modules = cloned
		.read_modules("en", &["z.ftl", "a.ftl", "z.ftl"])
		.unwrap();
	assert_eq!(
		modules
			.iter()
			.map(|(path, _)| path.as_str())
			.collect::<Vec<_>>(),
		["z.ftl", "a.ftl", "z.ftl"]
	);
	assert!(std::ptr::eq(modules[0].1.as_ref(), FIRST));
	assert!(std::ptr::eq(
		manifest.read("en", "z.ftl").unwrap().as_ref(),
		FIRST
	));
	assert_eq!(
		manifest.read("fr", "z.ftl").unwrap().as_ref(),
		b"title = French\n"
	);
	assert_eq!(manifest.embedded_modules().unwrap()[0].0, "fr");
	assert_eq!(manifest.embedded_modules().unwrap().len(), 4);
}

#[test]
fn embedded_contract_borrows_only_explicit_bytes() {
	let manifest = LocalizationManifest::__embedded((
		"en",
		"en",
		"translations",
		&[("en", "ui/menu.ftl", b"title = Menu\n")],
	));
	assert!(manifest.file_path().is_none());
	assert_eq!(manifest.path_origin(), None);
	assert_eq!(manifest.config().source_language, "en");
	assert_eq!(manifest.embedded_modules().unwrap().len(), 1);
	assert!(matches!(
		manifest.read("en", "ui/menu.ftl").unwrap(),
		Cow::Borrowed(_)
	));
	assert!(matches!(
		manifest.read("fr", "ui/menu.ftl"),
		Err(ManifestError::MissingModule { .. })
	));
	assert!(matches!(
		manifest.read("en", "absent.ftl"),
		Err(ManifestError::MissingModule { .. })
	));
}

#[test]
fn logical_requests_and_manual_configuration_cannot_escape_their_root() {
	let config = CatalogConfig {
		translations_directory: "translations".into(),
		source_language: "en".into(),
		default_language: "en".into(),
	};
	let manifest = LocalizationManifest::from_config(config, "missing/catalog.toml");

	for (locale, path) in [
		("../en", "ui.ftl"),
		("en/other", "ui.ftl"),
		("en", "../ui.ftl"),
		("en", "/ui.ftl"),
		("en", "archive://ui.ftl"),
		("en", "ui.txt"),
	] {
		assert!(matches!(
			manifest.read(locale, path),
			Err(ManifestError::Config { .. })
		));
	}

	let mut config = manifest.config().clone();
	config.translations_directory = "../outside".into();
	let manifest = LocalizationManifest::from_config(config, "missing/catalog.toml");
	assert!(matches!(
		manifest.read("en", "ui.ftl"),
		Err(ManifestError::Config { .. })
	));
	assert_eq!(
		manifest.file_path(),
		Some(Path::new("missing/catalog.toml"))
	);
}

#[cfg(feature = "manifest")]
#[test]
fn file_manifests_require_an_explicit_translation_directory() {
	use crate::{ConfigError, ConfigField, FieldError};

	for source in [
		"source-language = 'en'",
		"source-language = 'en'\ndefault-language = 'fr'",
		"source-language = 'en'\ntranslation-directory = '.'",
	] {
		let error = LocalizationManifest::parse(source, "localization.toml").unwrap_err();

		assert!(matches!(
			error,
			ManifestError::Config {
				source: ConfigError::InvalidField {
					field: ConfigField::TranslationsDirectory,
					reason: FieldError::Missing,
				},
			}
		));
	}
}

#[cfg(feature = "manifest")]
#[test]
fn file_manifests_reject_the_removed_directory_key() {
	let source = "source-language = 'en'\nlanguages-directory = 'texts'\n";

	assert!(matches!(
		LocalizationManifest::parse(source, "localization.toml"),
		Err(ManifestError::Config {
			source: crate::ConfigError::RemovedLanguagesDirectory,
		})
	));

	let both = format!("{source}translations-directory = 'texts'\n");
	assert!(matches!(
		LocalizationManifest::parse(&both, "localization.toml"),
		Err(ManifestError::Config {
			source: crate::ConfigError::ConflictingDirectories,
		})
	));
}

#[cfg(feature = "manifest")]
#[test]
fn parsing_contract_performs_no_io_and_preserves_host_origin() {
	let source = "translations-directory = '.'\nsource-language = 'en'\ndefault-language = 'fr'\n";
	let manifest = LocalizationManifest::parse(source, "memory://pack/catalog.toml").unwrap();

	assert_eq!(manifest.path_origin(), Some(PathOrigin::Explicit));
	assert_eq!(manifest.config().translations_directory, Path::new("."));
	assert_eq!(
		manifest.file_path(),
		Some(Path::new("memory://pack/catalog.toml"))
	);
	assert_eq!(manifest.config().default_language, "fr");
	assert!(manifest.embedded_modules().is_none());
	assert!(matches!(
		manifest.read("en", "ui.ftl"),
		Err(ManifestError::RequiresLoader { .. })
	));
}

#[cfg(feature = "manifest")]
#[test]
fn file_factory_reads_only_toml_then_requests_one_module() {
	use std::{
		fs,
		sync::atomic::{AtomicU64, Ordering},
	};
	static NEXT: AtomicU64 = AtomicU64::new(0);
	let directory = std::env::temp_dir().join(format!(
		"fluent-manifest-{}-{}",
		std::process::id(),
		NEXT.fetch_add(1, Ordering::Relaxed)
	));
	fs::create_dir(&directory).unwrap();
	let path = directory.join("catalog.toml");
	fs::write(
		&path,
		"source-language = 'en'\ntranslations-directory = 'texts'\n",
	)
	.unwrap();
	let manifest = LocalizationManifest::from_file(&path).unwrap();
	assert_eq!(manifest.path_origin(), Some(PathOrigin::Explicit));

	assert_eq!(manifest.config().default_language, "en");
	assert!(matches!(
		manifest.read("en", "ui.ftl"),
		Err(ManifestError::Io { .. })
	));
	fs::create_dir_all(directory.join("texts/en")).unwrap();
	fs::write(directory.join("texts/en/ui.ftl"), b"title = Ready\n").unwrap();
	fs::write(directory.join("texts/en/broken.ftl"), [255]).unwrap();
	assert_eq!(
		manifest.read("en", "ui.ftl").unwrap().as_ref(),
		b"title = Ready\n"
	);
	assert_eq!(manifest.read_modules("en", &["ui.ftl"]).unwrap().len(), 1);
	fs::remove_dir_all(directory).unwrap();
}

#[test]
#[cfg(feature = "build")]
fn a_shared_package_manifest_resolves_only_the_prepared_module() {
	let tmp = tempfile::tempdir().unwrap();
	let folder = tmp.path().join("es");
	std::fs::create_dir(&folder).unwrap();
	std::fs::write(folder.join("menu.ftl"), "title = Menú\n").unwrap();
	let config = CatalogConfig {
		translations_directory: ".".into(),
		source_language: "en".into(),
		default_language: "es".into(),
	};
	let shared =
		LocalizationManifest::from_package(config.clone(), "../shared/localization.toml").unwrap();
	assert_eq!(shared.clone().path_origin(), Some(PathOrigin::Package));
	let deployed = LocalizationManifest::from_config(config, tmp.path().join("absent.toml"));
	assert_eq!(deployed.path_origin(), Some(PathOrigin::Explicit));
	assert_eq!(
		deployed.read("es", "menu.ftl").unwrap().as_ref(),
		"title = Menú\n".as_bytes()
	);
}
