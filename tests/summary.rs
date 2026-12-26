#[path = "support/catalog.rs"]
mod fixture;

use fixture::Catalog;

#[test]
fn one_local_message_three_inherited_and_one_original_change_only_when_explicitly_copied() {
	let catalog = Catalog::new("[locales.es-MX]\nparent = 'es'\n");
	let original = "-device = device\nplay = Play\n    .tooltip = Start\n\
		quit = Quit\noptions = Options\nconnect = Connect { -device }\n\
		# @translate=no\nproduct = Orbit\n";
	let parent = "-device = dispositivo\nplay = Jugar\n    .tooltip = Empezar\n\
		quit = Salir\noptions = Opciones\nconnect = Conectar { -device }\n";
	catalog.write("en/menu.ftl", original);
	catalog.write("es/menu.ftl", parent);
	let local = "-device = equipo\nplay = Jugar\n    .tooltip = Iniciar\n";
	let scope = ["--locale", "es-MX"];
	catalog.write("es-MX/menu.ftl", local);
	let initial = catalog.report("summary", &scope, 0);
	assert!(
		initial.contains(
			"es-MX/menu.ftl Total=5 Local=1 Inherited=3 Original=1 Missing=0 Invalid=0 Unchecked=0"
		),
		"{initial}"
	);

	catalog.write("es-MX/menu.ftl", &format!("{local}quit = Salir\n"));
	let copied = catalog.report("summary", &scope, 0);
	assert!(
		copied.contains(
			"es-MX/menu.ftl Total=5 Local=2 Inherited=2 Original=1 Missing=0 Invalid=0 Unchecked=0"
		),
		"{copied}"
	);

	catalog.write("es-MX/menu.ftl", "play = Jugar\n");
	let invalid = catalog.report("summary", &scope, 1);
	assert!(
		invalid
			.contains("es-MX/menu.ftl Total=5 Local=0 Inherited=3 Original=1 Missing=0 Invalid=1"),
		"{invalid}"
	);
}

#[test]
fn count_attribute_only_messages_once_and_keep_unexpected_keys_outside_the_total() {
	let catalog = Catalog::new("");
	catalog.write(
		"en/menu.ftl",
		"button =\n    .label = Play\n    .hint = Start\n    .tooltip = Begin\nquit = Quit\n",
	);
	catalog.write(
		"es/menu.ftl",
		"button =\n    .label = Jugar\nextra = Más\n-helper = ayuda\n",
	);
	let report = catalog.report("summary", &["--locale", "es"], 1);
	assert!(
		report.contains("es/menu.ftl Total=2 Local=0 Inherited=0 Original=0 Missing=1 Invalid=1"),
		"{report}"
	);
	assert!(report.contains("extra"), "{report}");
}

#[test]
fn a_broken_source_leaves_an_unknown_total_and_keeps_the_independent_profile() {
	let catalog = Catalog::new("");
	catalog.write("en/menu.ftl", "play = {\n");
	catalog.write("es/menu.ftl", "play = Jugar\n");
	catalog.write("en/profile.ftl", "name = Name\n");
	catalog.write("es/profile.ftl", "name = Nombre\n");
	let report = catalog.report("summary", &["--locale", "es"], 1);
	let menu = report
		.lines()
		.find(|line| line.contains("es/menu.ftl") && line.contains("Unchecked"))
		.unwrap_or_else(|| panic!("{report}"));
	assert!(
		menu.contains("Total=?") || menu.contains("Total=unknown"),
		"{report}"
	);
	assert!(
		report.contains("es/profile.ftl Total=1 Local=1"),
		"{report}"
	);
	assert!(
		report.to_ascii_lowercase().contains("incomplete"),
		"{report}"
	);
}
