fluent_typed_codegen::translations!(mod texts);

#[test]
fn the_same_method_reads_both_embedded_greetings() {
	let manifest = texts::embed_manifest!();

	for (locale, expected) in [
		(texts::Locale::En, "Hello, Ada!"),
		(texts::Locale::Es, "¡Hola, Ada!"),
	] {
		let translations = texts::Translations::from_manifest(locale, &manifest).unwrap();
		let greeting = translations.presentation().hud().msg_greeting("Ada");

		assert_eq!(greeting.replace(['\u{2068}', '\u{2069}'], ""), expected);
	}
}
