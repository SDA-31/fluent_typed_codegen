//! Run generated structured accessors in a separate process, including on invalid updates.
use super::Fixture;
use std::fs;
use std::process::{Command, Output};

const SOURCE: &str = "\
# $icon (Element) - Icon
# -policy (Element) - Link
notice = { $icon } See { -policy }.
-policy = rules
";

const CONTROL: &str = "notice = { $icon } См. { -policy }.\n-policy = правила\n";

const NESTED: &str = "notice = { $icon } См. { 1 ->
   [1] { -policy }
  *[other] другое
    }.
-policy = правила
";

const INVALID: [&str; 3] = [
	"notice = { $icon } См. { -local }.\n-local = правила\n",
	"notice = { $icon } См. { $policy }.\n-policy = правила\n",
	"notice = { -policy } См. { $icon }.\n-policy = правила\n",
];

const CONSUMER: &str = r#"
l10n::translations!(mod texts);

fn checked_notice(menu: &texts::Menu) -> Result<texts::MenuNotice, l10n::FormatError> {
    Ok(menu.dsc_notice().try_format()?)
}

fn main() {
    let bytes = match std::env::args_os().nth(1) {
        Some(path) => std::fs::read(path).unwrap(),
        None => texts::embed_manifest!().read("ru", "menu.ftl").unwrap().into_owned(),
    };
    let valid = texts::Menu::validate(&bytes);
    let limited = texts::Menu::new_partial(texts::Locale::Ru, bytes.as_slice()).unwrap();
    let loaded = texts::Menu::new(texts::Locale::Ru, bytes);
    assert_eq!(limited.dsc_heading().try_format("Ada").unwrap(), limited.dsc_greeting().try_format("Ada").unwrap());

    let menu = match (valid, loaded) {
        (Ok(()), Ok(menu)) => menu,
        (Err(_), Err(_)) => {
            let error = limited.dsc_notice().try_format().unwrap_err();
            assert!(matches!(error, l10n::FormatError::Excluded(_)));
            println!("validate=err new=err");
            return;
        }
        _ => panic!("validate and new disagree"),
    };

    println!("validate=ok new=ok");
    let greeting = menu.msg_greeting("Ada");
    assert!(greeting.contains("Ada"));
    assert_eq!(menu.msg_heading("Ada"), greeting);
    assert_eq!(menu.dsc_heading().format("Ada"), greeting);
    assert_eq!(menu.dsc_heading().try_format("Ada").unwrap(), greeting);

    let arguments = menu.dsc_heading().info.arguments;
    assert_eq!(arguments.len(), 1);
    assert_eq!(arguments[0].name, "name");
    assert_eq!(arguments[0].kind, l10n::ArgumentKind::String);

    // Same segment count, wrong kinds. The direct accessor assumes validated bytes.
    let swapped = texts::Menu::new_unchecked(
        texts::Locale::Ru, "notice = { -policy } { $icon }\n-policy = rules\n",
    ).unwrap();
    assert!(matches!(swapped.dsc_notice().try_format(),
        Err(l10n::fluent_typed::L10nError::Format { id, .. }) if id == "notice"));

    let checked = menu.dsc_notice().try_format();
    let partial = limited.dsc_notice().try_format();
    if let Err(l10n::fluent_typed::L10nError::Format { id, .. }) = &checked {
        assert_eq!(id, "notice");
        for error in [partial.as_ref().unwrap_err(), &checked_notice(&menu).unwrap_err()] {
            let cause = error.l10n_error().unwrap();
            let source = std::error::Error::source(error).unwrap();
            assert!(std::ptr::eq(cause, source.downcast_ref().unwrap()));
            assert!(matches!(cause, l10n::fluent_typed::L10nError::Format { id, .. } if id == "notice"));
        }
        println!("try_format=err");
    }

    let notice = menu.msg_notice();
    assert_eq!(checked.unwrap(), notice);
    assert_eq!(partial.unwrap(), notice);
    assert_eq!(checked_notice(&menu).unwrap(), notice);
    let _: l10n::fluent_typed::prelude::ElementGap = notice.icon;
    assert_eq!(notice.s0, "");
    assert_eq!(notice.s1, " См. ");
    assert_eq!(notice.policy, "правила");
    assert_eq!(notice.s2, ".");
    println!("notice=ok");
}
"#;

fn consumer() -> Fixture {
	let fixture = Fixture::new();
	let generator = env!("CARGO_MANIFEST_DIR").replace('\\', "/");

	fixture.write("Cargo.toml", &format!(r#"[package]
name = "element-consumer"
version = "0.0.0"
edition = "2024"
[package.metadata.localization]
manifest = "localization.toml"
[workspace]
[dependencies]
l10n = {{ package = "fluent_typed_codegen", path = {generator:?}, default-features = false, features = ["runtime"] }}
[build-dependencies]
l10n = {{ package = "fluent_typed_codegen", path = {generator:?}, default-features = false, features = ["build"] }}
"#));
	fixture.write(
		"build.rs",
		r#"
fn main() -> std::process::ExitCode {
    match l10n::try_build() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("preparation failed: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
"#,
	);
	fixture.write("src/main.rs", CONSUMER);
	fixture.write(
		"localization.toml",
		"source-language = 'en'\ndefault-language = 'ru'\ntranslations-directory = 'locales'\n",
	);
	fixture.write(
		"locales/en/menu.ftl",
		&format!(
			"{SOURCE}# $name (String) - User\ngreeting = Hello, {{ $name }}!\nheading = {{ greeting }}\n"
		),
	);
	fixture
}

fn translation(notice: &str) -> String {
	format!("{notice}greeting = Привет, {{ $name }}!\nheading = {{ greeting }}\n")
}

fn build(fixture: &Fixture, extra: &[&str]) -> Output {
	Command::new(env!("CARGO"))
		.current_dir(&fixture.0)
		.args(["build", "--offline"])
		.args(extra)
		.env("CARGO_TARGET_DIR", fixture.0.join("target"))
		.output()
		.unwrap()
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
	Rejected,
	Rendered,
	SegmentPanic,
}

fn invoke(fixture: &Fixture, update: Option<&str>) -> Outcome {
	let binary = format!(
		"target/debug/element-consumer{}",
		std::env::consts::EXE_SUFFIX
	);
	let mut command = Command::new(fixture.0.join(binary));
	command.current_dir(&fixture.0).env("RUST_BACKTRACE", "0");

	if let Some(update) = update {
		fixture.write("update.ftl", &translation(update));
		command.arg("update.ftl");
	}

	let output = command.output().unwrap();
	let stdout = String::from_utf8(output.stdout).unwrap();
	let stderr = String::from_utf8_lossy(&output.stderr);

	// Distinguish the known upstream segment conversion failure from any other panic.
	if !output.status.success()
		&& stdout.trim() == "validate=ok new=ok\ntry_format=err"
		&& stderr.contains("Result::unwrap()")
		&& stderr.contains("Gap")
	{
		return Outcome::SegmentPanic;
	}

	assert!(output.status.success(), "{stdout}\n{stderr}");

	match stdout.trim() {
		"validate=err new=err" => Outcome::Rejected,
		"validate=ok new=ok\nnotice=ok" => Outcome::Rendered,
		_ => panic!("unexpected child output: {stdout}\n{stderr}"),
	}
}

#[test]
fn element_fields_and_indirect_arguments_across_reload_and_rebuild() {
	let fixture = consumer();
	fixture.write("locales/ru/menu.ftl", &translation(CONTROL));

	let control = build(&fixture, &[]);
	assert!(
		control.status.success(),
		"{}",
		String::from_utf8_lossy(&control.stderr)
	);
	assert_eq!(invoke(&fixture, None), Outcome::Rendered);
	assert_eq!(invoke(&fixture, Some(CONTROL)), Outcome::Rendered);

	for update in INVALID {
		assert_eq!(
			invoke(&fixture, Some(update)),
			Outcome::Rejected,
			"{update}"
		);
	}

	// First replace only the bytes in the existing binary.
	let external = invoke(&fixture, Some(NESTED));

	// Then rebuild with exactly the same translation and inspect the embedded bytes.
	fixture.write("locales/ru/menu.ftl", &translation(NESTED));
	let nested = build(&fixture, &["--locked"]);
	let rebuilt = if nested.status.success() {
		let result = invoke(&fixture, None);
		assert_ne!(
			result,
			Outcome::Rejected,
			"the newly prepared module must be loadable"
		);
		result
	} else {
		let diagnostic = String::from_utf8_lossy(&nested.stderr);
		assert!(
			diagnostic.contains("preparation failed:") && diagnostic.contains("notice"),
			"{diagnostic}"
		);
		Outcome::Rejected
	};

	let lock = fs::read_to_string(fixture.0.join("Cargo.lock")).unwrap();
	let lock = lock.parse::<toml_edit::DocumentMut>().unwrap();
	let mut dependencies = lock["package"]
		.as_array_of_tables()
		.unwrap()
		.iter()
		.filter(|entry| entry["name"].as_str() == Some("fluent-typed"));
	let dependency = dependencies.next().unwrap();
	assert!(
		dependencies.next().is_none(),
		"both paths need the same fluent-typed version"
	);
	let version = dependency["version"].as_str().unwrap();
	eprintln!("fluent-typed {version}: external={external:?}, rebuild={rebuilt:?}");

	// Reproduce the published limitation only on the original registry package.
	// Every candidate (including a local patch with the same version) must fix both paths.
	if version == "0.11.0"
		&& dependency
			.get("source")
			.and_then(toml_edit::Item::as_str)
			.is_some_and(|source| source.starts_with("registry+"))
	{
		assert_eq!(external, Outcome::SegmentPanic);
		assert_eq!(rebuilt, Outcome::SegmentPanic);
	} else {
		assert_ne!(external, Outcome::SegmentPanic);
		assert_ne!(rebuilt, Outcome::SegmentPanic);
	}
}

#[test]
fn generation_refuses_to_lose_source_element_methods() {
	for target in INVALID {
		let fixture = Fixture::new();
		let settings = fixture.catalogs();

		for (language, source) in [("de", SOURCE), ("fr", target), ("pt-BR", CONTROL)] {
			fixture.write(
				&format!("data/strings/languages/{language}/menu.ftl"),
				source,
			);
		}

		let error =
			crate::generate(&fixture.0, &fixture.0.join("generated"), &settings).unwrap_err();
		assert!(error.to_string().contains("notice"), "{target}: {error}");
	}
}

#[test]
fn ordinary_comments_are_not_promises_of_structured_methods() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();

	for language in ["de", "fr", "pt-BR"] {
		fixture.write(
			&format!("data/strings/languages/{language}/menu.ftl"),
			"# Discuss (Element) with @translator.\nnotice = Plain text\n",
		);
	}

	crate::generate(&fixture.0, &fixture.0.join("generated"), &settings).unwrap();
}
