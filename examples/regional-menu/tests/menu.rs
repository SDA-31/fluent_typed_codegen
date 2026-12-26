use std::process::Command;

fluent_typed_codegen::translations!(mod texts);

#[test]
fn the_same_accessor_reads_a_spanish_translation_and_the_regional_original() {
	let manifest = texts::embed_manifest!();

	for (locale, expected) in [
		(texts::Locale::En, "Orbit"),
		(texts::Locale::Es, "Órbita"),
		(texts::Locale::EsMx, "Orbit"),
	] {
		let menu = texts::Menu::from_manifest(locale, &manifest).unwrap();
		assert_eq!(menu.msg_product(), expected);
	}
}

#[test]
fn embedded_menu_combines_the_original_parent_and_local_entries() {
	let result = Command::new(env!("CARGO_BIN_EXE_regional-menu"))
		.output()
		.unwrap();

	assert!(result.status.success(), "{result:?}");

	let output = String::from_utf8(result.stdout).unwrap();
	let visible = output.replace(['\u{2068}', '\u{2069}'], "");
	let lines: Vec<_> = visible.lines().collect();

	assert_eq!(
		lines,
		[
			"Orbit",
			"Empezar — Jugar una partida",
			"Salir",
			"¡Hola, Ada!",
			"Has cosechado papas."
		]
	);
}
