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
