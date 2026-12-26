//! Exercise the same checked constructors against delivered modules and a fixed executable.
use super::{Fixture, cargo};
use crate::{Settings, export, generate};
use std::{fs, process::Command};

const CATALOG: &str = "data/strings/localization.toml";
const EN: &str = "data/strings/languages/en/menu.ftl";
const RU: &str = "data/strings/languages/ru/menu.ftl";
const REGION: &str = "data/strings/languages/ru-KZ/menu.ftl";

fn deliver(fixture: &Fixture, name: &str) -> crate::CatalogReport {
	let report = export(&fixture.0.join(CATALOG), &fixture.0.join(name)).unwrap();
	assert!(report.is_valid(), "{report:?}");
	report
}

#[test]
fn regional_delivery_and_updates_use_the_same_compiled_menu() {
	let fixture = Fixture::new();
	let settings = fixture.regional();
	generate(&fixture.0, &fixture.0.join("generated"), &settings).unwrap();
	deliver(&fixture, "delivery");

	// A second, independent contract exercises original templates and local terms.
	let terms = Fixture::new();
	let term_settings = terms.regional();
	terms.write(
		CATALOG,
		"translations-directory = 'languages'\nsource-language = 'en'\ndefault-language = 'ru-KZ'\n\
		[locales.ru-KZ]\nparent = 'ru'\n",
	);
	terms.write(EN, ORIGINAL);
	terms.write(RU, LOCAL);
	let unrelated = "OUTSIDE_MODULE_385104";
	terms.write(
		"data/strings/languages/en/other.ftl",
		&format!("# @translate=no\ntitle = {unrelated}\n"),
	);
	fs::remove_file(terms.0.join(REGION)).unwrap();
	fs::remove_dir(terms.0.join(REGION).parent().unwrap()).unwrap();
	generate(&terms.0, &fixture.0.join("terms"), &term_settings).unwrap();

	// Unselected modules must not expand even a single include during compilation.
	for locale in ["en", "ru", "ru-KZ"] {
		fs::remove_file(fixture.0.join(format!("terms/prepared/{locale}/other.ftl"))).unwrap();
	}

	let generator = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
	fixture.write("Cargo.toml", &format!(r#"[package]
name = "regional-probe"
version = "0.0.0"
edition = "2024"
[workspace]
[dependencies]
l10n = {{ package = "fluent_typed_codegen", path = {generator:?}, default-features = false, features = ["runtime"] }}
"#));
	fixture.write("src/main.rs", include_str!("regional_consumer.rs"));
	fixture.write("src/transports.rs", include_str!("transports.rs"));
	cargo(&fixture, &["build", "--offline", "--quiet"]);

	// Keep the executable unchanged as both compatible and incompatible deliveries arrive.
	let ru = fs::read_to_string(fixture.0.join(RU))
		.unwrap()
		.replace("Привет", "Здравствуй");
	fixture.write(RU, &ru);
	deliver(&fixture, "updated");
	fixture.write(RU, &ru.replace("-berry", "-fruit"));
	deliver(&fixture, "renamed-term");

	for path in [EN, RU] {
		let source = fs::read_to_string(fixture.0.join(path)).unwrap();
		fixture.write(path, &source.replace("$name", "$player"));
	}

	deliver(&fixture, "renamed");
	invalid_modules(&fixture, &settings);
	term_deliveries(&terms);

	let executable = fixture
		.0
		.join("target/debug")
		.join(format!("regional-probe{}", std::env::consts::EXE_SUFFIX));
	let binary = fs::read(&executable).unwrap();
	assert!(
		!binary
			.windows(unrelated.len())
			.any(|window| window == unrelated.as_bytes())
	);

	let result = Command::new(executable)
		.current_dir(&fixture.0)
		.arg(&terms.0)
		.output()
		.unwrap();
	assert!(
		result.status.success(),
		"{}",
		String::from_utf8_lossy(&result.stderr)
	);
}

fn invalid_modules(fixture: &Fixture, settings: &Settings) {
	fixture.regional();
	let original = fs::read_to_string(fixture.0.join("delivery/ru-KZ/menu.ftl"))
		.unwrap()
		.lines()
		.filter(|line| !line.starts_with('#'))
		.collect::<Vec<_>>()
		.join("\n");
	fixture.write(REGION, &original);
	generate(&fixture.0, &fixture.0.join("invalid-build"), settings).unwrap();

	let extra = |text: &str| format!("{original}\n{text}\n");
	let cases = [
		extra("broken = {"),
		extra("-play = Game"),
		extra("play =\n    .extra = Other"),
		extra("-term = A\n-term = B"),
		extra("-term = A\n    .case = B\n    .case = C"),
		original.replace("play = Начать", "play ="),
		original.replace(".tooltip = Открыть", ""),
		original.replace(".tooltip", ".hint"),
		original.replace("$name", "$other"),
		extra("-unused = { -missing }"),
		extra("-unused = { -berry(-missing) }"),
		extra("-unused = { play.missing }"),
		extra("-unused = { -berry.case ->\n   *[nom] Text\n}"),
		extra("-unused = { -berry(-unused) }"),
		extra("-unused = { -other }\n-other = { -unused }"),
	];

	for (i, text) in cases.iter().enumerate() {
		assert_ne!(text, &original);
		fixture.write(&format!("invalid/{i}.ftl"), text);
		fixture.write(REGION, text);
		assert!(
			generate(&fixture.0, &fixture.0.join("invalid-build"), settings).is_err(),
			"{text}"
		);
	}

	for path in [REGION, "invalid/utf8.ftl"] {
		fs::write(fixture.0.join(path), [0xff]).unwrap();
	}

	assert!(generate(&fixture.0, &fixture.0.join("invalid-build"), settings).is_err());
}

const ORIGINAL: &str = r#"# @translate=no
-brand = Orbit { -edition }
-edition = Plus
welcome = Launch { -brand }
-company = Orbit
# @translate=no
title = Welcome to { -company }!
# @translate=no
caption = { title }
# $n (Number) - Count
# @translate=no
quantity = { $n ->
    [one] { $n } item
   *[other] { $n } items
}
pickup = Pick up
quit = Quit
"#;

const LOCAL: &str = "-edition = Плюс\nwelcome = Запустить { -brand }\n-company = Орбита\n-weapon = секиру\npickup = Поднять { -weapon }\nquit = Выход\n";

fn term_deliveries(terms: &Fixture) {
	deliver(terms, "original");

	let missing = LOCAL.replace("-edition = Плюс\n", "");
	terms.write(RU, &missing);
	let invalid = export(&terms.0.join(CATALOG), &terms.0.join("missing")).unwrap();
	assert!(!invalid.is_valid());
	assert!(!terms.0.join("missing").exists());
	assert!(invalid.render("check", None).contains("-edition"));

	terms.write(
		EN,
		&ORIGINAL.replace("-edition = Plus", "# @translate=no\n-edition = Plus"),
	);
	deliver(terms, "both");

	terms.write(EN, ORIGINAL);
	terms.write(RU, &LOCAL.replace("Запустить { -brand }", "Играть"));
	deliver(terms, "unused");

	terms.write(
		RU,
		&LOCAL.replace("-edition = Плюс", "-edition = { -brand }"),
	);
	let cycle = export(&terms.0.join(CATALOG), &terms.0.join("cycle")).unwrap();
	assert!(!cycle.is_valid());
	assert!(cycle.render("check", None).contains("-brand"));

	terms.write(
		EN,
		&ORIGINAL.replacen(
			"# @translate=no",
			"# @translate=no\n# @localeFilterType=include\n# @localeFilterList=ru-KZ",
			1,
		),
	);
	terms.write(RU, &format!("{LOCAL}-brand = Орбит {{ -edition }}\n"));
	deliver(terms, "filtered");

	terms.write(REGION, "-brand = Орбит\n");
	let explicit = deliver(terms, "explicit");
	assert_eq!(explicit.warnings.len(), 1);
	assert!(explicit.warnings.first().unwrap().contains("-brand"));

	terms.write(REGION, "pickup = Подобрать предмет\n");
	deliver(terms, "no-weapon");
	terms.write(
		REGION,
		"pickup = Подобрать предмет\n-hint = Поднять { -weapon }\n",
	);
	deliver(terms, "via-hint");
}

#[test]
fn optional_original_term_is_included_once_from_each_kind_of_reference() {
	let fixture = Fixture::new();
	fixture.regional();
	fixture.write(
		EN,
		"# @translate=no\n-brand = Orbit\nplay = Play\n    .hint = Start\n",
	);
	fixture.write(REGION, "");

	for (index, source) in [
		"play = Играть\n    .hint = { -brand }",
		"play = Играть\n    .hint = Начать\n-unused = { -brand }",
		"play = Играть\n    .hint = Начать\n-unused = { $case ->\n    [acc] { -brand }\n   *[nom] Другое\n}",
		"play = Играть\n    .hint = Начать\n-unused = { -other(-brand) }\n-other = Текст",
		"play = { -brand } { -brand }\n    .hint = { -brand }",
	].iter().enumerate() {
		fixture.write(RU, source);
		let directory = format!("case-{index}");
		deliver(&fixture, &directory);
		let module = fs::read_to_string(fixture.0.join(directory).join("ru/menu.ftl")).unwrap();
		assert_eq!(module.matches("-brand = Orbit").count(), 1, "{module}");
	}
}
