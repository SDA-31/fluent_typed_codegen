//! Run through the actual file inventory, resolution, and grouped diagnostics.
use super::{Fixture, settings};
use crate::{BuildError, check, generate};
use std::{error::Error, fs};

const TOML: &str = "data/strings/localization.toml";
const EN: &str = "data/strings/languages/en/menu.ftl";
const RU: &str = "data/strings/languages/ru/menu.ftl";
const REGION: &str = "data/strings/languages/ru-KZ/menu.ftl";

fn report(fixture: &Fixture) -> crate::CatalogReport {
	check(&fixture.0.join(TOML), None, None).unwrap()
}

#[test]
fn partial_overrides_never_borrow_an_attribute_or_a_value() {
	let fixture = Fixture::new();
	fixture.regional();
	fixture.write(
		EN,
		"play = Play\n    .tooltip = Start\nlabel =\n    .alt = Read\n",
	);
	fixture.write(
		RU,
		"play = Играть\n    .tooltip = Начать\nlabel =\n    .alt = Читать\n",
	);

	for (source, key) in [
		("play = Открыть\n", "play.tooltip"),
		("play =\n    .tooltip = Начать\n", "play"),
		("label = Лишнее\n    .alt = Читать\n", "label"),
		("other = Лишнее\n", "other"),
	] {
		fixture.write(REGION, source);
		let summary = report(&fixture);
		let text = summary.render("check", None);
		assert!(!summary.is_valid() && text.contains(key), "{text}");
	}

	fixture.write(REGION, "label =\n    .alt = Прочитать\n");
	assert!(report(&fixture).is_valid());
}

#[test]
fn an_intermediate_original_is_not_a_regional_declaration() {
	let fixture = Fixture::new();
	fixture.write(TOML,"source-language='en'\ndefault-language='es-MX'\ntranslations-directory='languages'\n[locales.es-MX]\nparent='es-419'\n[locales.es-419]\nparent='es'\n");
	fixture.write(
		EN,
		"# @localeFilterType=exclude\n# @localeFilterList=es-419\nplay = Play\n",
	);
	fixture.write("data/strings/languages/es/menu.ftl", "play = Jugar\n");
	let output = fixture.0.join("build");
	generate(&fixture.0, &output, &settings()).unwrap();

	let prepared = |language| {
		fs::read_to_string(output.join(format!("prepared/{language}/menu.ftl"))).unwrap()
	};
	assert_eq!(prepared("es-419"), "play = Play\n");
	assert_eq!(prepared("es-MX"), "play = Jugar\n");

	fixture.write("data/strings/languages/es-419/menu.ftl", "play = Iniciar\n");
	generate(&fixture.0, &output, &settings()).unwrap();
	assert_eq!(prepared("es-MX"), "play = Iniciar\n");
	let text = report(&fixture).render("check", None);
	assert_eq!(
		text.matches("differs from the excluded original").count(),
		1,
		"{text}"
	);
}

#[test]
fn a_broken_source_keeps_unrelated_diagnostics_and_typed_causes() {
	let fixture = Fixture::new();
	fixture.regional();
	fixture.write(EN, "broken = {\n");
	fixture.write("data/strings/languages/en/other.ftl", "another = {\n");
	let result = report(&fixture);
	assert_eq!(result.causes().len(), 2);
	let text = result.render("summary", None);
	assert!(text.contains("ru-KZ/menu.ftl Total=unknown"), "{text}");
	assert!(text.contains("ru-KZ/other.ftl Total=unknown"), "{text}");

	let error = generate(&fixture.0, &fixture.0.join("build"), &settings()).unwrap_err();
	assert!(matches!(error, BuildError::Validation { .. }));
	assert!(
		error
			.source()
			.unwrap()
			.downcast_ref::<BuildError>()
			.is_some()
	);

	fs::remove_file(fixture.0.join("data/strings/languages/en/other.ftl")).unwrap();
	let result = report(&fixture);
	assert_eq!(result.causes().len(), 1);
	let checked = generate(&fixture.0, &fixture.0.join("build"), &settings())
		.unwrap_err()
		.to_string();
	assert!(
		checked.contains("skipped comparison for menu.ftl in en, ru, ru-KZ"),
		"{checked}"
	);
	assert!(
		result
			.render("summary", None)
			.contains("ru-KZ/menu.ftl Total=unknown")
	);
}

#[test]
fn invalid_inherited_arguments_point_at_the_original_unicode_column_once() {
	let fixture = Fixture::new();
	fixture.regional();
	fixture.write(
		EN,
		"# $name (String) - Name\nwelcome = Welcome, { $name }!\n",
	);
	fixture.write(RU, "# Translation\nwelcome = Привет, { $who }!\n");
	fs::remove_file(fixture.0.join(REGION)).unwrap();
	let result = report(&fixture);
	let text = result.render("check", None).replace('\\', "/");
	assert_eq!(
		text.matches("ru/menu.ftl:2:21: incompatible welcome")
			.count(),
		1,
		"{text}"
	);
	assert!(text.contains("expected $name, found $who"), "{text}");
	assert!(text.contains("affected: ru, ru-KZ"), "{text}");
	assert!(text.contains("en/menu.ftl:2"), "{text}");
}

#[test]
fn repeated_rules_use_real_file_lines_and_only_differences_warn() {
	let fixture = Fixture::new();
	fixture.regional();
	fixture.write(
		EN,
		"play = Play\n\n# Product name\n# @translate=yes\n# @translate=no\nproduct = Orbit\n",
	);
	fixture.write(RU, "play = Играть\nproduct = Orbit\n");
	fixture.write(REGION, "play = Играть\nproduct = Орбита\n");

	let result = report(&fixture);
	let text = result.render("check", None);
	assert!(result.is_valid(), "{text}");
	assert!(
		text.contains("line 5: repeated @translate overrides line 4"),
		"{text}"
	);
	assert!(text.contains("menu.ftl:5"), "{text}");
	assert_eq!(text.matches("warning:").count(), 2, "{text}");
}

#[test]
fn a_local_term_can_break_a_reference_reachable_only_through_its_parent() {
	let fixture = Fixture::new();
	fixture.regional();
	fixture.write(EN, "fruit = { -berry }\n-berry = mulberry\n");
	fixture.write(
		RU,
		"fruit = { -berry }\n-berry = { -local }\n-local = шелковица\n",
	);

	for source in ["-local = { -berry }\n", "-local = { -unknown }\n"] {
		fixture.write(REGION, source);
		let result = report(&fixture);
		let text = result.render("check", None);
		assert!(
			!result.is_valid() && text.contains("affected: ru-KZ"),
			"{text}"
		);
	}

	fixture.write(REGION, "-local = тутовник\n");
	assert!(report(&fixture).is_valid());
}
