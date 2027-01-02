//! Compile the generated runtime independently of the host build graph and source files.
use super::Fixture;
use crate::generate;
use std::{fs, path::PathBuf, process::Command};

#[test]
fn schema_only_compiles_without_ftl_and_checked_loading_enforces_upstream_contracts() {
	let fixture = Fixture::new();
	fixture.catalogs();
	fixture.write(
		"data/strings/localization.toml",
		"translations-directory = 'languages'\nsource-language = 'de'\n",
	);
	let output = fixture.0.join("generated");
	let contract = r#"language-name = EMBED_PAYLOAD_SENTINEL_482917 "quoted" \ language
# $enabled (Bool) - State.
flag = { $enabled ->
    [true] Enabled
   *[false] Disabled
}
# $icon (Element) - Slot.
prompt = Press { $icon } now
# $type (String) - Keyword argument.
keyword-type = { $type }
# $match (String) - Keyword argument.
keyword-match = { $match }
# $self (String) - Receiver keyword.
keyword-self = { $self }
# $Self (String) - Type keyword.
keyword-self-type = { $Self }
# $super (String) - Parent keyword.
keyword-super = { $super }
# $crate (String) - Crate keyword.
keyword-crate = { $crate }
# $args (String) - Previously shadowed by the accessor's argument map.
local-args = { $args }
# $segments (String) - Previously shadowed by structured output.
# $icon (Element) - Slot.
segment-sample = { $segments } { $icon } tail
"#;
	let mut originals = Vec::new();

	for language in ["de", "fr", "pt-BR"] {
		let options = format!("data/strings/languages/{language}/ui/options.ftl");
		fixture.write(&options, contract);

		for module in ["ui/main.ftl", "ui/options.ftl"] {
			let path = fixture
				.0
				.join(format!("data/strings/languages/{language}/{module}"));
			originals.push((path.clone(), fs::read(&path).unwrap()));
		}
	}

	let consumer = fixture.0.join("consumer");
	fs::create_dir(&consumer).unwrap();
	let settings = crate::Settings {
		manifest: PathBuf::from("../data/strings/localization.toml"),
	};
	generate(&consumer, &output, &settings).unwrap();
	let upstream = fs::read_to_string(output.join("modules/ui/options/translations.rs")).unwrap();
	assert!(!upstream.contains("EMBED_PAYLOAD_SENTINEL_482917"));
	assert!(!upstream.contains("LANG_DATA"));
	assert!(!upstream.contains("include_bytes!"));
	let metadata = fs::read_to_string(output.join("locale_modules.rs")).unwrap();
	assert!(!metadata.contains("EMBED_PAYLOAD_SENTINEL_482917"));

	for (path, _) in &originals {
		fs::remove_file(path).unwrap();
	}

	let generator = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
	let generator = generator.to_str().unwrap().replace('\\', "/");
	fixture.write(
		"Cargo.toml",
		&format!(
			r#"[package]
name = "codegen-runtime-probe"
version = "0.0.0"
edition = "2024"
[workspace]
[dependencies]
l10n = {{ package = "fluent_typed_codegen", path = {generator:?}, default-features = false, features = ["runtime"] }}
"#
		),
	);
	let generated = output.join("translations.rs");
	let source = format!(
		r#"#![deny(warnings)]
// Count checks at the generated API boundary without touching the library's runtime.
pub mod probe {{
    pub use l10n::*;

    std::thread_local! {{
        pub static CHECKS: std::cell::Cell<usize> = const {{ std::cell::Cell::new(0) }};
    }}

    pub fn __validate_module(
        bytes: &[u8],
        expected: &[(&str, &[&str])],
        messages: &'static [MessageInfo],
        contracts: &[fluent_typed::MessageContract],
    ) -> Result<(), ModuleLoadError> {{
        CHECKS.set(CHECKS.get() + 1);
        l10n::__validate_module(bytes, expected, messages, contracts)
    }}
}}

#[allow(dead_code, clippy::derivable_impls, clippy::too_many_arguments)]
pub mod texts {{
    use crate::probe as __fluent_codegen;
    use l10n::fluent_typed;
    include!({generated:?});
}}
"#
	);
	fixture.write("src/lib.rs", &source);
	cargo(&fixture, &["check", "--offline", "--quiet"]);

	for (path, bytes) in &originals {
		if path.ends_with("options.ftl") {
			fs::write(path, bytes).unwrap();
		}
	}

	fixture.write(
		"src/lib.rs",
		&format!("{source}\ntexts::embed_manifest! {{ pub const SELECTED = ui::Options; }}\n"),
	);
	cargo(&fixture, &["check", "--locked", "--offline", "--quiet"]);

	for (path, bytes) in originals {
		fs::write(path, bytes).unwrap();
	}

	fixture.write(
		"src/lib.rs",
		&format!(
			"{source}\n{}",
			r#"
#[test]
fn causes_survive_construction_and_manifest_reading() {
    use std::error::Error;
    use texts::{ui::Options,Locale::De,LoadError};
    fn shareable<T:Send+Sync+'static>(){}
    shareable::<LoadError>();
    let bytes=b"title = \xff";
    let error=Options::validate(bytes).unwrap_err();
    assert!(matches!(error,LoadError::Module{locale:None,..}));
    assert_eq!(error.utf8_error().unwrap().valid_up_to(),8);
    assert!(error.schema_error().is_none() && error.l10n_error().is_none());
    assert!(error.source().unwrap().source().unwrap().is::<std::str::Utf8Error>());
    let raw=Options::new_unchecked(De,bytes.to_vec()).unwrap_err();
    assert_eq!(raw.utf8_error().unwrap().valid_up_to(),8);
    let upstream=raw.l10n_error().unwrap();
    assert!(matches!(upstream,l10n::fluent_typed::L10nError::InvalidUtf8(_)));
    assert!(std::ptr::eq(upstream,raw.source().unwrap().source().unwrap().downcast_ref().unwrap()));

    for broken in ["broken = {","x = A\nx = B","-a = { -b }\n-b = { -a }\n"] {
        let bad=Options::new(De,broken).unwrap_err();
        assert!(matches!(bad,LoadError::Module{locale:Some(De),..}));
        assert!(std::ptr::eq(bad.schema_error().unwrap(),bad.source().unwrap().source().unwrap().downcast_ref().unwrap()));
        assert!(bad.l10n_error().is_none() && bad.utf8_error().is_none());
    }

    let embedded=texts::embed_manifest!();
    let source=String::from_utf8(embedded.read("de","ui/options.ftl").unwrap().into_owned()).unwrap();
    let wrong=source.replace("[true]","[yes]").replace("[false]","[no]").replace("Press { $icon } now","{ $icon } { $icon }");
    let failure=Options::new(De,wrong).unwrap_err();
    let upstream=failure.l10n_error().unwrap();
    let l10n::fluent_typed::L10nError::Validation{violations}=upstream else {panic!("{failure}")};
    assert!(violations.len()>=2);
    assert!(std::ptr::eq(upstream,failure.source().unwrap().source().unwrap().downcast_ref().unwrap()));
    assert!(failure.schema_error().is_none() && failure.utf8_error().is_none());

    let base=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("deployed");
    let files=l10n::LocalizationManifest::from_config(embedded.config().clone(),base.join("localization.toml"));
    let missing=Options::from_manifest(De,&files).unwrap_err();
    assert!(missing.source().unwrap().is::<l10n::ManifestError>());
    assert!(missing.source().unwrap().source().unwrap().is::<std::io::Error>());
    assert!(missing.l10n_error().is_none() && missing.utf8_error().is_none() && missing.schema_error().is_none());
    let folder=base.join("languages/de/ui");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("main.ftl"),embedded.read("de","ui/main.ftl").unwrap()).unwrap();
    std::fs::write(folder.join("options.ftl"),bytes).unwrap();
    let bad=texts::Translations::from_manifest(De,&files).unwrap_err();
    assert_eq!(bad.utf8_error().unwrap().valid_up_to(),8);
    assert!(matches!(bad,LoadError::Module{locale:Some(De),ref path,..} if path=="ui/options.ftl"));
}

#[test]
fn external_replacement_checks_the_new_bytes_and_keeps_the_previous_snapshot() {
    use texts::{LoadError, Translations, Ui, ui::{Main, Options}};

    let locale = "es-ar".parse().unwrap();
    let embedded = texts::embed_manifest!();
    let bytes = embedded.read("de", Options::PATH).unwrap();
    let options = std::str::from_utf8(&bytes).unwrap();
    let greeting = "greeting = Buenas, { $name }";
    let good = [(Main::PATH, greeting), (Options::PATH, options)];

    probe::CHECKS.set(0);
    Translations::validate_modules(&good).unwrap();
    Ui::validate_modules(&good).unwrap();
    assert_eq!(probe::CHECKS.replace(0), 4);

    let snapshot = Translations::from_modules(locale, &good).unwrap();
    assert_eq!(probe::CHECKS.replace(0), 2);

    let incompatible = "different = Text";
    let bad = [(Main::PATH, incompatible), (Options::PATH, options)];
    assert!(matches!(Translations::validate_modules(&bad),
        Err(LoadError::Module { locale: None, path, .. }) if path == Main::PATH));
    assert!(matches!(Translations::from_modules(locale, &bad),
        Err(LoadError::Module { locale: Some(id), path, .. }) if id == locale && path == Main::PATH));
    assert!(Ui::from_modules(locale, &bad).is_err());
    assert!(Main::new(locale, incompatible).is_err());
    assert_eq!(probe::CHECKS.replace(0), 4);

    assert!(Main::new_unchecked(locale, incompatible).is_ok());
    assert!(Ui::from_modules_unchecked(locale, &bad).is_ok());
    assert!(Translations::from_modules_unchecked(locale, &bad).is_ok());
    assert!(Translations::from_modules_unchecked(locale, &bad[..1]).is_err());

    let shared = snapshot.clone();
    assert!(std::ptr::eq(&**snapshot.ui().main(), &**shared.ui().main()));

    for name in ["Ada", "Kim"] {
        let leaf = shared.ui().main();
        assert!(leaf.msg_greeting(name).contains(name));
        assert_eq!(leaf.msg_greeting(name), leaf.dsc_greeting().try_format(name).unwrap());
    }

    assert_eq!(probe::CHECKS.get(), 0);
}

#[test]
fn omitted_startup_language_selects_the_source() {
    assert_eq!(texts::Locale::default(), texts::Locale::De);
    assert_eq!(texts::Locale::default().as_ref(), texts::SOURCE_LANGUAGE);
    assert_eq!(texts::DEFAULT_LANGUAGE, texts::SOURCE_LANGUAGE);
}

#[test]
fn standalone_validation_preserves_bool_and_element_contracts() {
    let manifest = texts::embed_manifest!();
    let bytes = manifest.read("de", "ui/options.ftl").unwrap();
    let source = std::str::from_utf8(&bytes).unwrap();
    let valid = texts::ui::Options::new(texts::Locale::De, bytes.as_ref()).unwrap();
    assert_eq!(valid.msg_flag(true), "Enabled");
    let owned = texts::ui::Options::new(texts::Locale::De, bytes.to_vec()).unwrap();
    assert_eq!(owned.msg_flag(true), valid.msg_flag(true));
    let string = texts::ui::Options::new(texts::Locale::De, source.to_owned()).unwrap();
    assert_eq!(string.msg_flag(true), valid.msg_flag(true));
    assert!(format!("{owned:?}").contains("Options"));

    let prompt: texts::ui::OptionsPrompt = valid.msg_prompt();
    assert_eq!(prompt.s0, "Press ");
    assert_eq!(prompt.s1, " now");

    let bad_bool = source.replace("[true]", "[maybe]");
    let bad_element = source.replace("Press { $icon } now", "Press { $icon } then { $icon }");

    for bad in [bad_bool, bad_element] {
        assert!(texts::ui::Options::validate(bad.as_bytes()).is_err());
        let borrowed_error = texts::ui::Options::new(texts::Locale::De, bad.as_bytes()).unwrap_err();
        let owned_error = texts::ui::Options::new(texts::Locale::De, bad.as_bytes().to_vec()).unwrap_err();
        assert_eq!(borrowed_error.to_string(), owned_error.to_string());
        assert!(texts::ui::Options::new_unchecked(texts::Locale::De, bad.as_bytes().to_vec()).is_ok());
        assert!(texts::ui::Options::new_unchecked(texts::Locale::De, bad.as_bytes()).is_ok());
    }

    assert_eq!(valid.msg_language_name(), "EMBED_PAYLOAD_SENTINEL_482917 \"quoted\" \\ language");

    for (actual, expected) in [
        (valid.msg_keyword_type("type"), "type"),
        (valid.msg_keyword_match("match"), "match"),
        (valid.msg_keyword_self("self"), "self"),
        (valid.msg_keyword_self_type("Self"), "Self"),
        (valid.msg_keyword_super("super"), "super"),
        (valid.msg_keyword_crate("crate"), "crate"),
        (valid.msg_local_args("arguments"), "arguments"),
    ] {
        assert!(actual.contains(expected), "{actual}");
    }

    let segments: texts::ui::OptionsSegmentSample = valid.msg_segment_sample("content");
    assert!(segments.s0.contains("content"));
    assert_eq!(segments.s1, " tail");

    let all = texts::Translations::from_manifest(texts::Locale::De, &manifest).unwrap();
    let file_manifest = l10n::LocalizationManifest::from_config(
        manifest.config().clone(),
        concat!(env!("CARGO_MANIFEST_DIR"), "/data/strings/localization.toml"),
    );
    let file_catalog = texts::Translations::from_manifest(texts::Locale::De, &file_manifest).unwrap();
    let file_leaf = texts::ui::Options::from_manifest(texts::Locale::De, &file_manifest).unwrap();
    assert_eq!(file_catalog.ui().options().msg_flag(true), file_leaf.msg_flag(true));
    assert_eq!(file_leaf.msg_flag(true), all.ui().options().msg_flag(true));
    assert!(format!("{file_catalog:?}").contains("Translations"));

    let main = all.ui().main().clone();
    let options = all.ui().options().clone();
    let ui = texts::Ui::__from_parts(texts::Locale::De, main, options).unwrap();
    assert!(std::ptr::eq(&**ui.options(), &**all.ui().options()));
}
"#
		),
	);
	cargo(&fixture, &["test", "--locked", "--offline", "--quiet"]);
}

#[test]
fn generation_features_stay_in_the_host_dependency_graph() {
	let fixture = Fixture::new();
	let generator = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
	let generator = generator.to_str().unwrap().replace('\\', "/");
	fixture.write(
		"build.rs",
		"fn main() { let _: fn() -> std::process::ExitCode = l10n::build; }\n",
	);

	for resolver in ["2", "3"] {
		fixture.write("Cargo.toml", &format!(r#"[package]
name = "codegen-context-probe"
version = "0.0.0"
edition = "2024"
[workspace]
resolver = {resolver:?}
[dependencies]
l10n = {{ package = "fluent_typed_codegen", path = {generator:?}, default-features = false, features = ["runtime"] }}
[build-dependencies]
l10n = {{ package = "fluent_typed_codegen", path = {generator:?}, default-features = false, features = ["build"] }}
"#));
		fixture.write(
			"src/lib.rs",
			"pub use l10n::fluent_typed;\npub fn contract(value: l10n::LocalizationManifest) -> l10n::LocalizationManifest { value }\n",
		);
		cargo(&fixture, &["check", "--offline", "--quiet"]);
		let graph = run_cargo(
			&fixture,
			&[
				"tree",
				"--locked",
				"--offline",
				"--edges",
				"normal",
				"--prefix",
				"none",
				"--format",
				"{p} features=[{f}]",
			],
		);
		assert!(
			graph.status.success(),
			"{}",
			String::from_utf8_lossy(&graph.stderr)
		);
		let graph = String::from_utf8(graph.stdout).unwrap();
		assert!(graph.contains("fluent-typed v0.11.0"), "{graph}");
		assert!(graph.contains("fluent-syntax v0.12.0"), "{graph}");

		assert!(
			graph
				.lines()
				.any(|line| line.starts_with("fluent_typed_codegen v")
					&& line.ends_with("features=[runtime]")),
			"{graph}"
		);
		assert!(
			graph
				.lines()
				.any(|line| line.starts_with("fluent-typed v")
					&& line.ends_with("features=[langneg]")),
			"{graph}"
		);

		for dependency in ["prettyplease", "toml_edit"] {
			assert!(
				!graph
					.lines()
					.any(|line| line.starts_with(&format!("{dependency} v"))),
				"{graph}"
			);
		}

		fixture.write(
			"src/lib.rs",
			"use l10n::build;\npub fn runtime_build() { let _ = build; }\n",
		);
		let output = run_cargo(&fixture, &["check", "--locked", "--offline", "--quiet"]);
		let stderr = String::from_utf8_lossy(&output.stderr);
		assert!(
			!output.status.success(),
			"resolver {resolver} leaked host generation APIs"
		);
		assert!(
			stderr.contains("E0432") && stderr.contains("l10n::build"),
			"{stderr}"
		);
	}
}

#[test]
fn translations_reports_a_missing_runtime_feature_without_leaking_host_features() {
	let fixture = Fixture::new();
	let generator = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
	fixture.write("build.rs", "fn main() {}\n");
	fixture.write("src/lib.rs", "l10n::translations!(pub mod texts);\n");

	for resolver in ["2", "3"] {
		fixture.write("Cargo.toml", &format!(r#"[package]
name = "codegen-missing-runtime-probe"
version = "0.0.0"
edition = "2024"
[workspace]
resolver = {resolver:?}
[dependencies]
l10n = {{ package = "fluent_typed_codegen", path = {generator:?}, default-features = false }}
[build-dependencies]
l10n = {{ package = "fluent_typed_codegen", path = {generator:?}, default-features = false, features = ["build"] }}
"#));
		let output = run_cargo(&fixture, &["check", "--offline", "--quiet"]);
		let stderr = String::from_utf8_lossy(&output.stderr);
		assert!(
			!output.status.success(),
			"resolver {resolver} leaked host runtime features"
		);
		assert!(stderr.contains("enable feature `runtime`"), "{stderr}");
		assert!(!stderr.contains("OUT_DIR"), "{stderr}");
	}
}

pub(super) fn run_cargo(fixture: &Fixture, args: &[&str]) -> std::process::Output {
	Command::new(env!("CARGO"))
		.current_dir(&fixture.0)
		.args(args)
		.env("CARGO_TARGET_DIR", fixture.0.join("target"))
		.output()
		.unwrap()
}

fn cargo(fixture: &Fixture, args: &[&str]) {
	let output = run_cargo(fixture, args);
	assert!(
		output.status.success(),
		"{}",
		String::from_utf8_lossy(&output.stderr)
	);
}

#[path = "regional.rs"]
mod regional;

#[test]
fn one_manifest_builds_two_editions_without_changing_sources() {
	let fixture = Fixture::new();
	let manifest = "translations-directory='standard'\nsource-language='en'\n";
	fixture.write("localization.toml", manifest);

	for folder in ["standard", "extended"] {
		fixture.write(
			&format!("{folder}/en/ui.ftl"),
			"# $name (String) - Player\ngreeting = Hello { $name }!\n",
		);
		fixture.write(
			&format!("{folder}/es/ui.ftl"),
			"greeting = Hola { $name }!\n",
		);
	}
	fixture.write("extended/es-419/ui.ftl", "greeting = Buenas { $name }!\n");
	let generator = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
	fixture.write("Cargo.toml",&format!(r#"[package]
name="editions"
version="0.0.0"
edition="2024"
[package.metadata.localization]
manifest="localization.toml"
[workspace]
[dependencies]
l10n={{package="fluent_typed_codegen",path={generator:?},default-features=false,features=["runtime"]}}
[build-dependencies]
l10n={{package="fluent_typed_codegen",path={generator:?},default-features=false,features=["build"]}}
"#));
	fixture.write(
		"build.rs",
		r#"
fn main() -> std::process::ExitCode {
    println!("cargo::rerun-if-env-changed=EDITION");
    let options=l10n::CatalogBuildOptions::default();
    match std::env::var("EDITION").unwrap().as_str() {
        "a" => l10n::build_with_options(options
            .with_output_directory("unused")
            .with_output_directory("app/texts")
            .with_startup_language("es-419")
            .with_translations_directory("extended")
            .without_bidi_isolation()),
        "b" => l10n::build_with_options(options
            .with_output_directory("second")
            .with_translations_directory("extended")
            .with_startup_language("es-419")
            .without_bidi_isolation()),
        _=>l10n::build(),
    }
}"#,
	);
	fixture.write("src/main.rs",r#"
l10n::translations!(mod texts);
fn main(){
    let edition=std::env::var("EDITION").unwrap();
    let extended=edition!="base";
    let root=std::path::Path::new(env!("OUT_DIR"));
    let output=root.join(match edition.as_str() {
        "a" => "app/texts",
        "b" => "second",
        _ => "",
    });
    assert!(!root.join("unused").exists());
    for path in ["translations.rs","locale_modules.rs","modules/ui/translations.rs",
                 "prepared/en/ui.ftl",".fluent-typed-codegen.json"] {
        assert!(output.join(path).is_file(), "missing {path} under {output:?}");
    }
    let locale=texts::Locale::default();
    let embedded=texts::embed_manifest!();
    let config=embedded.config();
    let file=texts::manifest();
    assert_eq!(file.config(), config);
    assert_eq!(file.path_origin(), Some(l10n::PathOrigin::Package));
    assert_eq!(texts::MANIFEST_CONFIG,include_str!("../localization.toml"));
    assert_eq!(texts::DEFAULT_LANGUAGE,if extended {"es-419"} else {"en"});
    assert_eq!(config.default_language,texts::DEFAULT_LANGUAGE);
    assert_eq!(texts::SOURCE_LANGUAGE,"en");
    assert_eq!(texts::TRANSLATIONS_DIRECTORY,if extended {"extended"} else {"standard"});
    assert_eq!(config.translations_directory,std::path::Path::new(texts::TRANSLATIONS_DIRECTORY));
    for manifest in [&file,&embedded] {
        let ui=texts::Ui::from_manifest(locale,manifest).unwrap();
        assert_eq!(ui.msg_greeting("Ada"),if extended {"Buenas Ada!"} else {"Hello \u{2068}Ada\u{2069}!"});
    }
}"#);
	for edition in ["base", "a", "b", "base"] {
		let result = Command::new(env!("CARGO"))
			.current_dir(&fixture.0)
			.args(["run", "--offline", "--quiet"])
			.env("CARGO_TARGET_DIR", fixture.0.join("target"))
			.env("EDITION", edition)
			.output()
			.unwrap();
		assert!(
			result.status.success(),
			"{edition}: {}",
			String::from_utf8_lossy(&result.stderr)
		);
		assert_eq!(
			fs::read_to_string(fixture.0.join("localization.toml")).unwrap(),
			manifest
		);
	}

	// Run the last base build with only its FTL file, outside the source package.
	let module = "standard/en/ui.ftl";
	let install = fixture.0.join("installed");
	fs::create_dir_all(install.join("standard/en")).unwrap();
	fs::copy(fixture.0.join(module), install.join(module)).unwrap();

	let executable = fixture
		.0
		.join("target/debug")
		.join(format!("editions{}", std::env::consts::EXE_SUFFIX));
	let result = Command::new(executable)
		.current_dir(&install)
		.env("EDITION", "base")
		.output()
		.unwrap();

	assert!(
		result.status.success(),
		"{}",
		String::from_utf8_lossy(&result.stderr)
	);

	// The same dependency alias also works in a checked-in Rust module.
	fixture.write(
		"build.rs",
		r#"
fn main() -> std::process::ExitCode {
    l10n::build_with_options(l10n::CatalogBuildOptions::default()
        .with_output_directory("app/texts")
        .with_ftl_output(l10n::FtlOutputOptions::multi_file("gen"))
        .with_output_file_path("src/texts.rs"))
}"#,
	);
	fixture.write(
		"src/main.rs",
		r#"
#![deny(warnings)]
mod texts;

fn main() {
    let ui = texts::Ui::from_manifest(texts::Locale::En, &texts::manifest()).unwrap();
    assert!(ui.msg_greeting("Ada").contains("Ada"));
    assert_eq!(ui.dsc_greeting().format("Ada"), ui.msg_greeting("Ada"));
    let es = texts::Locale::Es;
    let bytes = include_bytes!("../gen/es.ftl");
    let translated = texts::Ui::new(es, es.ftl_bytes(texts::Ui::PATH, bytes).unwrap()).unwrap();
    assert!(translated.msg_greeting("Ada").contains("Hola"));
    assert_eq!(texts::MANIFEST_CONFIG, include_str!("../localization.toml"));
}"#,
	);
	cargo(&fixture, &["run", "--offline", "--locked", "--quiet"]);

	fixture.write(
		"src/main.rs",
		r#"
mod texts;

fn main() {
    let _ui = texts::Ui::from_manifest(texts::Locale::En, &texts::embed_manifest!()).unwrap();
}"#,
	);
	let result = run_cargo(&fixture, &["check", "--offline", "--locked", "--quiet"]);
	let diagnostics = String::from_utf8_lossy(&result.stderr);
	assert!(result.status.success(), "{diagnostics}");
	assert!(
		diagnostics.contains("method `msg_greeting` is never used"),
		"{diagnostics}"
	);
	assert_eq!(diagnostics.matches("warning:").count(), 1, "{diagnostics}");
}

#[test]
fn validation_filename_can_supply_a_working_extension_after_an_upgrade() {
	struct Validator;

	impl crate::Extension for Validator {
		fn filename(&self) -> &str {
			"validation.rs"
		}

		fn root_items(&self, _: &[crate::Scope]) -> Vec<syn::Item> {
			vec![syn::parse_quote! {
				impl Translations {
					pub fn module_count() -> usize {
						MODULES.len()
					}
				}
			}]
		}
	}

	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	let output = fixture.0.join("generated");
	let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
		.to_str()
		.unwrap()
		.replace('\\', "/");
	fixture.write(
		"Cargo.toml",
		&format!(
			r#"[package]
name = "validation-extension"
version = "0.0.0"
edition = "2024"
[workspace]
[dependencies]
l10n = {{package="fluent_typed_codegen",path={path:?},default-features=false,features=["runtime"]}}
"#
		),
	);
	fixture.write(
		"src/main.rs",
		r#"
pub mod texts {
    use l10n as __fluent_codegen;
    use l10n::fluent_typed;
    include!("../generated/validation.rs");
}
fn main(){
    assert!(texts::Translations::module_count()>0);
    assert!(texts::ui::Main::validate(b"broken = {").unwrap_err().schema_error().is_some());
}
"#,
	);
	for upgrade in [false, true] {
		if upgrade {
			fixture.write("generated/validation.rs", "// old validator");
		}

		crate::generate_with_extension(&fixture.0, &output, &settings, &Validator).unwrap();
		cargo(&fixture, &["run", "--offline", "--quiet"]);
		generate(&fixture.0, &output, &settings).unwrap();
		assert!(!output.join("validation.rs").exists());
	}
}

#[test]
fn scoped_constructors_cannot_shadow_child_accessors() {
	for path in [
		"custom-locale.ftl",
		"ui/from-modules.ftl",
		"ui/screens/from-modules-unchecked.ftl",
		"ui/validate-modules.ftl",
	] {
		assert!(
			matches!(
				crate::tree::Node::build(&[path.to_owned()]),
				Err(crate::BuildError::ReservedName { .. })
			),
			"{path}"
		);
	}
}
