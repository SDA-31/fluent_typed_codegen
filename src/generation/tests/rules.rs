use super::{Rule, parse};
use fluent_syntax::{ast::Entry, parser};

#[test]
fn directives_attach_to_both_messages_and_terms() {
	for definition in ["product = Orbit", "-product = Orbit"] {
		for (comment, excluded) in [
			("# @translate = no", "ru"),
			("# @translate=no\n# @localeFilterList=ru", "ru"),
			("# @localeFilterList = |ru,ja|", "fr"),
			(
				"# @localeFilterType = exclude\n# @localeFilterList=ru-KZ",
				"ru-KZ",
			),
		] {
			let ftl = format!("{comment}\n{definition}");
			let resource = parser::parse(ftl.as_str()).unwrap();
			let attached = match &resource.body[0] {
				Entry::Message(message) => message.comment.is_some(),
				Entry::Term(term) => term.comment.is_some(),
				_ => panic!("unexpected definition"),
			};

			let (rule, warnings) = parse(comment, attached).unwrap();
			assert!(warnings.is_empty());
			assert!(rule.excluded(excluded));
			assert!(rule.strip(comment).is_empty());

			let detached = format!("{comment}\n\n{definition}");
			let resource = parser::parse(detached.as_str()).unwrap();
			assert!(matches!(resource.body[0], Entry::Comment(_)));
			let error = parse(comment, false).unwrap_err();
			assert!(
				error.contains("line 1") && error.contains("blank line"),
				"{error}"
			);
		}
	}
}

#[test]
fn locale_filters_apply_the_requested_policy_in_any_order() {
	for (translate, kind, original_locales, translated_locales) in [
		("yes", "include", ["fr", "en"], ["es-MX", "ja"]),
		("yes", "exclude", ["es-MX", "ja"], ["fr", "en"]),
		("no", "include", ["es-MX", "ja"], ["fr", "en"]),
		("no", "exclude", ["fr", "en"], ["es-MX", "ja"]),
	] {
		let lines = [
			format!("# @translate={translate}"),
			format!("# @localeFilterType={kind}"),
			String::from("# @localeFilterList=|es,ja|"),
		];

		for order in [
			[0, 1, 2],
			[0, 2, 1],
			[1, 0, 2],
			[1, 2, 0],
			[2, 0, 1],
			[2, 1, 0],
		] {
			let comment = order.map(|i| lines[i].as_str()).join("\n");
			let (rule, warnings) = parse(&comment, true).unwrap();

			assert!(warnings.is_empty(), "{comment}: {warnings:?}");
			assert!(rule.strip(&comment).is_empty());

			for locale in original_locales {
				assert!(rule.excluded(locale), "{comment} in {locale}");
			}

			for locale in translated_locales {
				assert!(!rule.excluded(locale), "{comment} in {locale}");
			}
		}
	}
}

#[test]
fn filter_defaults_and_repeats_use_the_final_directive_values() {
	for translate in ["", "# @translate=yes\n"] {
		let comment = format!("{translate}# @localeFilterList=es");
		let (rule, warnings) = parse(&comment, true).unwrap();

		assert!(warnings.is_empty());
		assert!(!rule.excluded("es-MX"));
		assert!(rule.excluded("fr"));
	}

	let comment = "# @translate=yes\n# @localeFilterList=es\n# @translate=no";
	let (rule, warnings) = parse(comment, true).unwrap();

	assert_eq!(warnings.len(), 1);
	assert!(warnings[0].contains("line 3: repeated @translate overrides line 1"));
	assert_eq!(rule.line(), Some(2));
	assert!(rule.excluded("es-MX"));
	assert!(!rule.excluded("fr"));

	let (rule, warnings) = parse("# @translate=no\n# @localeFilterList=*", true).unwrap();

	assert!(warnings.is_empty());
	assert!(rule.excluded("es-MX"));
	assert!(rule.excluded("fr"));
}

#[test]
fn ordinary_comments_and_translated_directives_are_preserved() {
	let ordinary = "### @translate=no\n## @localeFilterList=ja\n# @author\n# See @translate=no\n# @translateNote=no\n# $title (String) - Label.";
	let (rule, warnings) = parse(ordinary, false).unwrap();
	assert!(warnings.is_empty());
	assert!(!rule.excluded("en"));
	assert_eq!(rule.strip(ordinary), ordinary);

	// Policy is only parsed for the source language.
	let translation = "# @translate=no\n# @localeFilterType=wrong\n";
	let neutral = Rule::default();
	assert!(!neutral.excluded("ru"));
	assert_eq!(neutral.strip(translation), translation);
}

#[test]
fn repeated_directives_keep_the_last_value_and_both_locations() {
	let comment = "# Note\r\n# @translate = no\r\n# $name (String)\r\n# @translate=yes";
	let (rule, warnings) = parse(comment, true).unwrap();
	assert!(!rule.excluded("fr"));
	assert_eq!(rule.line(), Some(4));
	assert_eq!(warnings.len(), 1);
	assert!(warnings[0].contains("line 2") && warnings[0].contains("line 4"));
	assert_eq!(rule.strip(comment), "# Note\r\n# $name (String)");

	let comment = "# @localeFilterList=de\n# @localeFilterType=include\n# Note\n# @localeFilterType=exclude\n# @localeFilterList=|ru, ja|\n";
	let (rule, warnings) = parse(comment, true).unwrap();
	assert_eq!(warnings.len(), 2);
	assert!(warnings[0].contains("line 2") && warnings[0].contains("line 4"));
	assert!(warnings[1].contains("line 1") && warnings[1].contains("line 5"));
	assert_eq!(rule.line(), Some(5));
	assert_eq!(rule.strip(comment), "# Note\n");
	assert!(!rule.excluded("de"));
	assert!(rule.excluded("ru-KZ"));
	assert!(rule.excluded("ja"));
}

#[test]
fn a_valid_repeat_cannot_hide_an_invalid_value() {
	for comment in [
		"# @translate",
		"# @localeFilterList",
		"# @localeFilterType=",
		"# @translate=maybe\n# @translate=yes",
		"# @localeFilterType=all\n# @localeFilterType=exclude\n# @localeFilterList=de",
		"# @localeFilterList=ja,,ru\n# @localeFilterList=de",
		"# @localeFilterType=exclude",
		"# @translate=unknown\n# @localeFilterList=ja",
		"# @localeFilterList=\n# @translate=no",
		"# @localeFilterType=include\n# @translate=no",
	] {
		let error = parse(comment, true).unwrap_err();
		assert!(error.contains("line 1"), "{comment}: {error}");
	}
}

#[test]
fn invalid_literals_and_language_ranges_report_their_line() {
	for list in [
		"",
		"||",
		"|ru",
		"ja|",
		"|ru||",
		"ru,ja",
		"|ru,|",
		"|,ja|",
		"|ja, ,ru|",
		"ru--KZ",
		"-de",
		"fr-",
		"3ru",
		"ru_KZ",
		"a123",
		"abcdefghi",
		"ru-123456789",
		"zh-*TW",
		"ру",
		"en-é",
		"en 419",
	] {
		let comment = format!("# Note\n# @localeFilterList={list}");
		let error = parse(&comment, true).unwrap_err();
		assert!(
			error.contains("line 2") && error.contains("@localeFilterList"),
			"{list}: {error}"
		);
	}
}

#[test]
fn extended_filtering_matches_the_target_tag_independently_of_parents() {
	for (range, matches, misses) in [
		("ru", "RU-kz", "rus"),
		("|ja,ru|", "ru", "fr"),
		("es-419", "es-419", "es-MX"),
		("de-DE", "de-Latn-DE", "de-x-DE"),
		("de-*-DE", "de-DE", "de-Deva"),
		("de-*-DE", "de-Deva-DE-1996", "de-1-DE"),
		("*-CH", "it-Latn-CH", "ch"),
		("de-*", "de", "fr-DE"),
		("de-x-DE", "de-x-DE", "de-DE"),
	] {
		let list = format!("# @localeFilterList={range}");
		let (rule, _) = parse(&list, true).unwrap();
		assert!(!rule.excluded(matches), "{range} should match {matches}");
		assert!(rule.excluded(misses), "{range} should not match {misses}");

		let (inverse, _) = parse(&format!("{list}\n# @localeFilterType=exclude"), true).unwrap();
		assert!(inverse.excluded(matches));
		assert!(!inverse.excluded(misses));
	}

	let (all, _) = parse("# @localeFilterList=*", true).unwrap();
	assert!(!all.excluded("es-MX"));
}
