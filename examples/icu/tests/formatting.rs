use std::process::Command;

#[test]
fn decimal_strings_preserve_visible_precision_across_locales() {
	let result = Command::new(env!("CARGO_BIN_EXE_fluent-codegen-icu"))
		.output()
		.unwrap();

	assert!(result.status.success(), "{result:?}");

	let output = String::from_utf8(result.stdout).unwrap();
	let visible = output.replace(['\u{2068}', '\u{2069}'], "");

	assert_eq!(
		visible.lines().collect::<Vec<_>>(),
		[
			"1 item left",
			"1.0 items left",
			"5 items left",
			"22 items left",
			"Queda 1 elemento",
			"Queda 1,0 elemento",
			"Quedan 5 elementos",
			"Quedan 22 elementos",
			"Остался 1 предмет",
			"Осталось 1,0 предмета",
			"Осталось 5 предметов",
			"Осталось 22 предмета",
		]
	);
}

fluent_typed_codegen::translations!(mod texts);

#[test]
fn native_selectors_accept_numbers_directly() {
	let manifest = texts::embed_manifest!();
	let english = texts::Translations::from_manifest(texts::Locale::En, &manifest).unwrap();

	assert_eq!(english.numbers().msg_native(0), "Empty");
	assert_eq!(english.numbers().msg_native(1), "One item");
	assert_eq!(english.numbers().msg_native(2), "Several items");
}
