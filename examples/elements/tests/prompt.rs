use std::process::Command;

#[test]
fn each_translation_places_the_key_in_its_own_sentence() {
	let result = Command::new(env!("CARGO_BIN_EXE_fluent-codegen-elements"))
		.output()
		.unwrap();

	assert!(result.status.success(), "{result:?}");

	let output = String::from_utf8(result.stdout).unwrap();

	assert_eq!(
		output.lines().collect::<Vec<_>>(),
		["Press [E] to continue", "Para continuar, pulsa [E]."]
	);
}
