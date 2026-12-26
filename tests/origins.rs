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
		"# $name (String) - Player.\ntitle = Paused by { $name }\nheading = { title }\n",
	);
	catalog.write(
		"es/ui/pause-menu.ftl",
		"title = Pausa de { $name }\nheading = { title }\n",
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

	// Searching the FTL still finds a definition whose indirect argument prevents method generation.
	let heading = catalog.report("origins", &["--locale", "es-MX", "--key", "heading"], 0);
	assert!(
		heading.contains("heading Inherited") && heading.contains("es/ui/pause-menu.ftl:2"),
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
