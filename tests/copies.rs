#[path = "support/catalog.rs"]
mod fixture;

use fixture::Catalog;

#[test]
fn a_deliberate_copy_keeps_its_local_origin_until_removed() {
	let catalog = Catalog::new("[locales.es-MX]\nparent = 'es-419'\n");
	catalog.write("en/menu.ftl", "play = Play\n");
	catalog.write("es-419/menu.ftl", "play = Jugar\n");
	let scope = ["--locale", "es-MX"];

	for text in ["play = Jugar\n", "# Intentional copy\nplay = Jugar\n"] {
		catalog.write("es-MX/menu.ftl", text);
		let check = catalog.report("check", &scope, 0);
		assert!(
			!check.contains("copy of") && !check.contains("warning:"),
			"{check}"
		);
		let copies = catalog.report("copies", &scope, 0);
		assert!(
			copies.contains("es-MX/menu.ftl play copy of es-419"),
			"{copies}"
		);
	}

	catalog.write("es-419/menu.ftl", "# New wording\nplay = Iniciar\n");
	let copies = catalog.report("copies", &scope, 0);
	assert!(!copies.contains("play copy of"), "{copies}");
	let local = catalog.report("origins", &scope, 0);
	assert!(
		local.contains("play Local") && local.contains("/es-MX/menu.ftl:2"),
		"{local}"
	);

	catalog.write("es-MX/menu.ftl", "# No override\n");
	let inherited = catalog.report("origins", &scope, 0);
	assert!(
		inherited.contains("play Inherited")
			&& inherited.contains("/es-419/menu.ftl:2")
			&& inherited.contains("es-MX -> es-419"),
		"{inherited}"
	);
	assert!(!inherited.contains("warning:"), "{inherited}");
}

#[test]
fn only_actual_inheritors_are_listed_for_a_copy_at_an_excluded_parent() {
	let catalog = Catalog::new("[locales.es-MX]\n[locales.es-419]\n");
	catalog.write(
		"en/menu.ftl",
		"# @localeFilterType=exclude\n# @localeFilterList=es-419\nplay = Play\n",
	);
	catalog.write("es/menu.ftl", "play = Jugar\n");
	catalog.write("es-419/menu.ftl", "play = Play\n");
	catalog.write("es-AR/menu.ftl", "play = Play\n");
	let copies = catalog.report("copies", &["--key", "play"], 0);
	let parent = copies
		.lines()
		.find(|line| line.starts_with("es-419/menu.ftl play copy of en"))
		.unwrap_or_else(|| panic!("{copies}"));
	assert!(
		parent.contains("inherited by: es-MX") && !parent.contains("es-AR"),
		"{copies}"
	);

	for (text, origin) in [
		("# No explicit translation\n", "/es/menu.ftl:1"),
		("play = Play\n", "/es-419/menu.ftl:1"),
		("play = Iniciar\n", "/es-419/menu.ftl:1"),
	] {
		catalog.write("es-419/menu.ftl", text);
		let origins = catalog.report("origins", &["--key", "play"], 0);
		assert!(
			origins
				.lines()
				.any(|line| line.starts_with("es-MX/menu.ftl play Inherited")
					&& line.contains(origin)),
			"{origins}"
		);
		assert!(origins.contains("es-AR/menu.ftl play Local"), "{origins}");
	}
}

#[test]
fn copy_comparison_uses_named_attributes_and_patterns_without_evaluating_them() {
	let catalog = Catalog::new("");
	let parent = r#"-brand = Orbit
play = A B
    .label = Play
    .hint = Start
# $count (Number) - Items.
items = { $count ->
    [one] One
   *[other] Many
}
owner = { -brand(case: "acc") }
"#;
	catalog.write("en/menu.ftl", parent);
	catalog.write("es/menu.ftl", parent);
	let rearranged = parent.replace(
		".label = Play\n    .hint = Start",
		".hint = Start\n    .label = Play",
	);
	catalog.write("es-MX/menu.ftl", &rearranged);
	let copies = catalog.report("copies", &[], 0);

	for key in ["play", "items", "owner"] {
		assert!(
			copies.contains(&format!("es-MX/menu.ftl {key} copy of es")),
			"{copies}"
		);
	}

	// es has no ordinary fallback, even though it has exactly the same text as en.
	assert!(!copies.contains("es/menu.ftl play copy"), "{copies}");

	let changed = rearranged
		.replace(
			".hint = Start\n    .label = Play",
			".hint = Play\n    .label = Start",
		)
		.replace(
			"    [one] One\n   *[other] Many",
			"   *[other] Many\n    [one] One",
		)
		.replace("\"acc\"", "\"nom\"");
	catalog.write("es-MX/menu.ftl", &changed);
	let changed = catalog.report("copies", &[], 0);

	for key in ["play", "items", "owner"] {
		assert!(
			!changed.contains(&format!("es-MX/menu.ftl {key} copy")),
			"{changed}"
		);
	}

	catalog.write("es-MX/menu.ftl", &rearranged.replace("A B", "A  B"));
	let spaces = catalog.report("copies", &["--key", "play"], 0);
	assert!(!spaces.contains("play copy"), "{spaces}");
}
