use super::equivalent;

#[test]
fn copy_rules_ignore_comments_and_attribute_order() {
	let play = "play = Jugar\n    .hint = Empezar\n    .label = Ir";

	for copy in [
		"# @translate=no\nplay = Jugar\n    .hint = Empezar\n    .label = Ir",
		"## Menu\n# Button\nplay=Jugar\n  .label = Ir\n  .hint = Empezar",
	] {
		assert!(equivalent(play, copy));
	}

	assert!(equivalent(
		"play =\n    .label = Ir\n    .hint = Empezar",
		"play =\n    .hint = Empezar\n    .label = Ir"
	));
	assert!(equivalent(
		"# Game\n-brand = Orbit\n    .short = O\n    .long = Orbit",
		"-brand = Orbit\n    .long = Orbit\n    .short = O"
	));
	assert!(equivalent(
		"play =\n    One\n    Two",
		"play =\n      One\n      Two"
	));
}

#[test]
fn copy_rules_preserve_pattern_structure() {
	for (original, changed) in [
		("play = A B", "play = A  B"),
		("play = Orbit", "play = { \"Orbit\" }"),
		("play = { -brand }", "play = { -edition }"),
		(
			"play = { -brand(case: \"acc\") }",
			"play = { -brand(case: \"nom\") }",
		),
		("play = A\n    .hint = B", "play = A\n    .hint = C"),
		("play = A\n    .hint = B", "play = A"),
		("play = A\n    .hint = B", "play =\n    .hint = B"),
		(
			"play = A\n    .x = B\n    .y = C",
			"play = A\n    .y = B\n    .x = C",
		),
		("-brand = Orbit", "brand = Orbit"),
		("-brand = Orbit", "-brand = Orbita"),
		("play = Jugar", "quit = Jugar"),
		(
			"n = { $n ->\n    [one] One\n   *[other] Many\n}",
			"n = { $n ->\n   *[other] Many\n    [one] One\n}",
		),
	] {
		assert!(equivalent(original, original), "{original}");
		assert!(equivalent(changed, changed), "{changed}");
		assert!(!equivalent(original, changed), "{original} vs {changed}");
	}
}

#[test]
fn copy_rules_require_one_valid_definition() {
	for invalid in [
		"",
		"# Only a comment",
		"play = {",
		"a = A\nb = B",
		"a = A\n    .x = B\n    .x = C",
	] {
		assert!(!equivalent(invalid, invalid), "{invalid}");
	}
}

#[test]
fn descriptor_prefixes_and_type_names_are_checked_per_leaf() {
	use crate::{CatalogBuildOptions, Settings, generation::pipeline::generate_inner};
	use std::fs;
	let fixture = tempfile::tempdir().unwrap();
	let base = fixture.path();
	let settings = Settings {
		manifest: "localization.toml".into(),
	};
	fs::write(
		base.join(&settings.manifest),
		"translations-directory='.'\nsource-language='en'\n",
	)
	.unwrap();
	fs::create_dir(base.join("en")).unwrap();
	let output = tempfile::tempdir().unwrap();
	for name in ["messages", "iter", "message-info"] {
		fs::write(base.join(format!("en/{name}.ftl")), "key = Example\n").unwrap();
	}
	let run = |prefix: &str, descriptor: &str| {
		generate_inner(
			base,
			output.path(),
			&settings,
			&CatalogBuildOptions::default()
				.with_prefix(prefix)
				.with_descriptor_prefix(descriptor),
			None,
		)
	};
	for direct in ["msg_", "tr_"] {
		for descriptor in ["dsc_", "describe_"] {
			run(direct, descriptor).unwrap();
			let code = fs::read_to_string(output.path().join("translations.rs")).unwrap();
			assert!(code.contains(&format!("fn {descriptor}key(")));
		}
	}
	assert!(run("tr_", "tr_").is_err());
	for keys in [
		"key2 = First\nkey-2 = Second\n",
		"key = First\n    .hint = Hint\nkey-hint = Second\n",
	] {
		fs::write(base.join("en/messages.ftl"), keys).unwrap();
		let err = run("msg_", "dsc_").unwrap_err().to_string();
		assert!(err.contains("messages.ftl") && err.contains("key"), "{err}");
	}
}
