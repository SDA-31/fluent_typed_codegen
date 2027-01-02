use crate::schema;

#[test]
fn schema_rejects_changed_variables_and_duplicate_messages() {
	let expected = "hello = Hello { $name }\n";
	assert!(schema::validate("hello = Hallo { $name }\n", expected).is_ok());
	assert!(schema::validate("hello = Hallo { $other }\n", expected).is_err());
	assert!(schema::validate("hello = A\nhello = B\n", expected).is_err());
}

#[test]
fn explicit_messages_are_whole_and_omitted_messages_can_be_resolved_later() {
	let expected = schema::schema(
		"button = Play\n    .hint = Start\nlabel =\n    .text = Title\nexit = Exit\n",
	)
	.unwrap();

	for text in [
		"button = Jouer\n    .hint = Démarrer\n",
		"label =\n    .text = { -title }\n",
		"-title = Titre\n",
		"",
	] {
		let declared = schema::schema(text).unwrap();
		schema::validate_explicit(&declared, &expected).unwrap();
	}

	for (text, missing_or_extra) in [
		("button = Jouer\n", "button.hint"),
		("button =\n    .hint = Démarrer\n", "button"),
		("label = Titre\n    .text = Titre\n", "label"),
		(
			"label =\n    .text = Titre\n    .extra = Plus\n",
			"label.extra",
		),
		("other = Autre\n", "other"),
	] {
		let declared = schema::schema(text).unwrap();
		assert_eq!(
			schema::validate_explicit(&declared, &expected),
			Err(crate::SchemaError::ChangedKeys(vec![
				missing_or_extra.to_owned()
			])),
		);
	}
}

#[test]
fn terms_can_be_local_replaced_or_removed_without_changing_public_contracts() {
	let plain = "pickup = Pick up the axe\n";
	let original = "-weapon = Axe\npickup = Pick up the { -weapon }\n";
	let local = "-axe = { $case ->\n    [acc] секиру\n   *[nom] секира\n}\npickup = Поднять { -axe(case: \"acc\") }\n";
	let replacement = "-weapon = { -axe }\n-axe = секиру\npickup = Поднять { -weapon }\n";

	for (target, source) in [(local, plain), (replacement, original), (plain, original)] {
		check_both(target, source).unwrap();
	}
}

#[test]
fn public_references_functions_and_arguments_stay_required() {
	let source = "title = Title\n    .hint = Help\ntext = { title } { NUMBER($count) }\n";

	for pattern in [
		"{ title.hint } { NUMBER($count) }",
		"{ title } { $count }",
		"{ title } { NUMBER($other) }",
		"{ title } { NUMBER($count) } { -term($extra) }",
		"{ -term } { NUMBER($count) }",
	] {
		let target = format!("title = Titre\n    .hint = Aide\ntext = {pattern}\n-term = Texte\n");
		assert_eq!(
			check_both(&target, source),
			Err(crate::SchemaError::ChangedKeys(vec!["text".to_owned()])),
			"{pattern}",
		);
	}
}

#[test]
fn complete_modules_require_all_public_values_and_attributes() {
	let source = "button = Play\n    .hint = Start\nlabel =\n    .text = Title\n";
	let target = "button = Jouer\nlabel = Titre\n    .extra = Plus\n";

	assert_eq!(
		check_both(target, source),
		Err(crate::SchemaError::ChangedKeys(vec![
			"button.hint".into(),
			"label".into(),
			"label.extra".into(),
			"label.text".into(),
		])),
	);
}

#[test]
fn reference_ranges_keep_repeated_occurrences_sigils_and_attributes() {
	let source = "title = Привет { $name } и { $name }\r\n    .hint = { -term($name) } { title.text }\r\n-term = { -other.gender ->\r\n   *[noun] { NUMBER($count) }\r\n}\r\n";
	let mut found = Vec::new();

	let actual = schema::schema_with_references(source, |key, reference, range| {
		found.push((key.to_owned(), reference.to_owned(), range));
	})
	.unwrap();

	assert_eq!(actual, schema::schema(source).unwrap());
	assert_eq!(actual["title"].len(), 1);
	assert!(
		found
			.windows(2)
			.all(|pair| pair[0].2.end <= pair[1].2.start)
	);
	assert_eq!(
		found
			.iter()
			.map(|(key, reference, range)| (
				key.as_str(),
				reference.as_str(),
				&source[range.clone()]
			))
			.collect::<Vec<_>>(),
		[
			("title", "variable:name", "$name"),
			("title", "variable:name", "$name"),
			("title.hint", "term:term.", "-term"),
			("title.hint", "variable:name", "$name"),
			("title.hint", "message:title.text", "title.text"),
			("-term", "term:other.gender", "-other.gender"),
			("-term", "function:NUMBER", "NUMBER"),
			("-term", "variable:count", "$count"),
		]
	);
}

#[test]
fn whole_declarations_share_a_namespace_even_when_attributes_do_not_overlap() {
	for text in [
		"item = Item\nitem =\n    .hint = Hint\n",
		"item =\n    .name = Name\nitem =\n    .hint = Hint\n",
		"item = Item\n    .name = Name\n    .name = Name\n",
		"-item = First\n-item = Second\n",
		"-item = Item\n    .name = Name\n    .name = Name\n",
	] {
		assert!(
			matches!(
				check_both(text, ""),
				Err(crate::SchemaError::DuplicateKey(_))
			),
			"{text}"
		);
	}

	for text in [
		"item = Item\n-item = Item\n",
		"-item = Item\nitem =\n    .name = Name\n",
	] {
		assert_eq!(
			check_both(text, ""),
			Err(crate::SchemaError::NameCollision("item".to_owned())),
		);
	}
}

#[test]
fn every_reference_requires_the_exact_value_or_attribute_even_in_unused_terms() {
	for (text, key, target) in [
		("-hidden = { -missing }\n", "-hidden", "-missing"),
		(
			"-hidden = { -other(-missing) }\n-other = Other\n",
			"-hidden",
			"-missing",
		),
		("-hidden = { NUMBER(-missing) }\n", "-hidden", "-missing"),
		("-hidden = { { -missing } }\n", "-hidden", "-missing"),
		(
			"-hidden = Text\n    .hint = { item }\nitem =\n    .hint = Help\n",
			"-hidden.hint",
			"item",
		),
		(
			"-hidden = { item.hint }\nitem = Item\n",
			"-hidden",
			"item.hint",
		),
		(
			"-hidden = { -other.case ->\n   *[acc] OK\n}\n-other = Word\n",
			"-hidden",
			"-other.case",
		),
		(
			"-hidden = { $case ->\n    [acc] { -missing }\n   *[nom] OK\n}\n",
			"-hidden",
			"-missing",
		),
	] {
		assert_eq!(
			check_both(text, text),
			Err(crate::SchemaError::UndefinedReference {
				key: key.to_owned(),
				target: target.to_owned()
			}),
			"{text}",
		);
	}
}

#[test]
fn cycles_include_unreachable_terms_attributes_and_arguments() {
	for text in [
		"-hidden = { -hidden }\n",
		"-a = { -b }\n-b = { -a }\n",
		"-a = { -b(-a) }\n-b = Other\n",
		"-a = { item.hint }\nitem = OK\n    .hint = { -a }\n",
	] {
		assert!(
			matches!(
				check_both(text, text),
				Err(crate::SchemaError::CyclicReference { .. })
			),
			"{text}"
		);
	}

	let shared = "-a = { -c }\n-b = { -c }\n-c = OK\n";
	check_both(shared, "").unwrap();
}

fn check_both(target: &str, source: &str) -> Result<(), crate::SchemaError> {
	let expected = schema::schema(source).unwrap();
	let entries = expected
		.iter()
		.map(|(key, refs)| {
			(
				key.as_str(),
				refs.iter().map(String::as_str).collect::<Vec<_>>(),
			)
		})
		.collect::<Vec<_>>();
	let entries = entries
		.iter()
		.map(|(key, refs)| (*key, refs.as_slice()))
		.collect::<Vec<_>>();
	let build = schema::validate(target, source);
	let runtime =
		super::validation::validate_schema(target, &entries, &[]).map_err(|error| match error {
			crate::SchemaError::Mismatches(changes) => {
				crate::SchemaError::ChangedKeys(changes.into_iter().map(|diff| diff.key).collect())
			}
			other => other,
		});
	assert_eq!(build, runtime, "{target}");
	build
}

#[test]
fn diagnostics_only_walk_the_module_again_on_failure() {
	use super::validation::{DIAGNOSTIC_PASSES, validate_schema};
	let entries: &[(&str, &[&str])] = &[("title", &[]), ("title.tooltip", &["variable:name"])];
	let before = DIAGNOSTIC_PASSES.get();
	validate_schema("title = OK\n    .tooltip = { $name }\n", entries, &[]).unwrap();
	assert_eq!(DIAGNOSTIC_PASSES.get(), before);
	let invalid = "title = Sí\n    .tooltip = ¡Hola { $who }!\n";
	let Err(crate::SchemaError::Mismatches(changes)) = validate_schema(invalid, entries, &[])
	else {
		panic!("missing diagnostic")
	};
	assert_eq!(DIAGNOSTIC_PASSES.get(), before + 1);
	let actual = &changes[0].unexpected[0];
	assert_eq!(&invalid[actual.range.clone()], "$who");
	assert_eq!(actual.line, 2);
	assert_eq!(actual.column, 24);
}

#[test]
fn nesting_guard_precedes_the_parser_without_limiting_shallow_files() {
	let nested = |count| format!("title = {}1{}\n", "{ ".repeat(count), " }".repeat(count));
	schema::schema(&nested(100)).unwrap();
	assert!(matches!(
		schema::schema(&nested(101)),
		Err(crate::SchemaError::GuardedParse(_))
	));

	let wide: String = (0..180)
		.map(|i| format!("key-{i} = {{ $arg }}\n"))
		.collect();
	assert_eq!(schema::schema(&wide).unwrap().len(), 180);
}

#[test]
fn invalid_utf8_and_malformed_deep_inputs_fail_before_schema_traversal() {
	let invalid = b"title = \xff\n";
	assert!(matches!(
		super::validate_module(invalid, &[], &[], &[]),
		Err(crate::ModuleLoadError::Utf8(_))
	));
	assert!(matches!(
		super::accept_module("menu.ftl", invalid, &[], &[], &[]),
		Err(crate::ModuleLoadError::Utf8(_))
	));

	let malformed = format!("title = {{ {}1\n", "NUMBER(".repeat(5000));
	let result = schema::schema_with_references(&malformed, |_, _, _| panic!("unsafe walk"));
	assert!(matches!(result, Err(crate::SchemaError::GuardedParse(_))));
}
