#[path = "support/catalog.rs"]
mod fixture;

use fixture::Catalog;

#[test]
fn search_returns_all_ftl_matches_including_inherited_modules_and_omitted_methods() {
	let catalog = Catalog::new("[locales.es-MX]\nparent = 'es'\n");
	catalog.write("en/ui/main-menu.ftl", "title = Main menu\n");
	catalog.write("es/ui/main-menu.ftl", "title = Inicio\n");
	catalog.write("es-MX/ui/main-menu.ftl", "# Local\ntitle = Menú\n");
	catalog.write(
		"en/ui/pause-menu.ftl",
		"# $count (String)\ntitle = Paused by { $count }\n# $count (Number)\ntotal = { $count }\nheading = { title } { total }\n",
	);
	catalog.write(
		"es/ui/pause-menu.ftl",
		"title = Pausa de { $count }\ntotal = { $count }\nheading = { title } { total }\n",
	);

	catalog.report("check", &[], 1);
	catalog.report("check", &["--allow-untyped-arguments"], 1);
	catalog.report(
		"check",
		&["--locale", "es-MX", "--module", "ui/main-menu.ftl"],
		0,
	);
	let tree = catalog.report("tree", &["--locale", "es-MX"], 0);
	assert!(
		tree.contains("ui/main-menu.ftl") && tree.contains("ui/pause-menu.ftl"),
		"{tree}"
	);

	let titles = catalog.report("origins", &["--locale", "es-MX", "--key", "title"], 0);
	let matches: Vec<_> = titles
		.lines()
		.filter(|line| line.contains(".ftl title "))
		.collect();
	assert_eq!(matches.len(), 2, "{titles}");
	assert!(
		matches
			.iter()
			.any(|line| line.contains("title Local") && line.contains("es-MX/ui/main-menu.ftl:2")),
		"{titles}"
	);
	assert!(
		matches.iter().any(|line| line.contains("title Inherited")
			&& line.contains("es/ui/pause-menu.ftl:1")
			&& line.contains("es-MX -> es")),
		"{titles}"
	);
	assert!(!titles.contains(".ftl heading "), "{titles}");

	// The two references require incompatible types for the same argument.
	let heading = catalog.report("origins", &["--locale", "es-MX", "--key", "heading"], 0);
	assert!(
		heading.contains("heading Inherited") && heading.contains("es/ui/pause-menu.ftl:3"),
		"{heading}"
	);
	assert!(
		!heading.contains("msg_heading") && !heading.contains("ui::"),
		"{heading}"
	);
}

#[test]
fn an_original_reports_the_rule_location_and_a_missing_key_stops_at_the_branch_root() {
	let catalog = Catalog::new("[locales.es-419]\ninheritance = 'root'\n[locales.es-MX]\n");
	catalog.write(
		"en/menu.ftl",
		"# Product\n# @translate=no\nproduct = Orbit\nquit = Quit\n",
	);
	catalog.write("es/menu.ftl", "quit = Salir\n");
	catalog.write("es-419/menu.ftl", "quit = Cerrar\n");
	let scope = ["--locale", "es-MX"];
	let report = catalog.report("origins", &scope, 0);
	let original = report
		.lines()
		.find(|line| line.contains("product Original"))
		.unwrap_or_else(|| panic!("{report}"));
	assert!(
		original.contains("en/menu.ftl:3")
			&& original.contains("rule:")
			&& original.contains("en/menu.ftl:2"),
		"{report}"
	);

	catalog.write("es-419/menu.ftl", "# Missing quit\n");
	let missing = catalog.report("origins", &scope, 1);
	assert!(
		missing.contains("quit") && missing.contains("es-MX -> es-419"),
		"{missing}"
	);
	assert!(!missing.contains("es-MX -> es-419 -> es"), "{missing}");
}

#[test]
fn filtered_messages_use_the_original_or_the_parent_without_losing_local_overrides() {
	let catalog = Catalog::new("[locales.es-MX]\nparent = 'es'\n");
	let scope = ["--locale", "es-MX", "--key", "title"];
	catalog.write("es/menu.ftl", "title = Inicio\n");

	for (translate, kind, range, expected) in [
		("no", "include", "es-MX", "Original"),
		("yes", "exclude", "es-MX", "Original"),
		("no", "exclude", "es", "Inherited"),
		("yes", "include", "es", "Inherited"),
	] {
		let source = format!(
			"# @translate={translate}\n# @localeFilterType={kind}\n# @localeFilterList={range}\ntitle = Home\n"
		);
		catalog.write("en/menu.ftl", &source);
		let report = catalog.report("origins", &scope, 0);

		assert!(
			report.contains(&format!("es-MX/menu.ftl title {expected}")),
			"{report}"
		);
		assert!(report.contains("en/menu.ftl:3"), "{report}");
		assert!(!report.contains("warning:"), "{report}");
	}

	catalog.write(
		"en/menu.ftl",
		"# @translate=no\n# @localeFilterList=es-MX\ntitle = Home\n",
	);
	catalog.write("es-MX/menu.ftl", "title = Principal\n");
	let report = catalog.report("origins", &scope, 0);

	assert!(report.contains("es-MX/menu.ftl title Local"), "{report}");
	assert_eq!(report.matches("warning:").count(), 1, "{report}");
	assert!(
		report.contains("differs from the excluded original"),
		"{report}"
	);
}

#[test]
fn a_filtered_no_still_requires_translations_elsewhere() {
	let catalog = Catalog::new("");
	catalog.write(
		"en/menu.ftl",
		"# @translate=no\n# @localeFilterList=es\ntitle = Home\n",
	);
	catalog.write("es/menu.ftl", "# Keep the original\n");
	catalog.write("fr/menu.ftl", "# Missing translation\n");

	let spanish = catalog.report("origins", &["--locale", "es"], 0);
	assert!(spanish.contains("es/menu.ftl title Original"), "{spanish}");

	let french = catalog.report("check", &["--locale", "fr"], 1);
	assert!(french.contains("fr/menu.ftl: missing title"), "{french}");
}
