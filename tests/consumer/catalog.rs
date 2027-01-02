//! Exercise the generated API as a consumer with a renamed dependency.
l10n::translations!(pub mod texts);

texts::embed_manifest! {
	const EMBEDDED = Translations;
}

fn load(locale: texts::Locale) -> Result<texts::Translations, texts::LoadError> {
	texts::Translations::from_manifest(locale, &EMBEDDED)
}

#[test]
fn combined_ftl_preserves_module_boundaries_and_duplicate_keys() {
	use texts::{Locale, Menu, presentation::Hud};

	let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/all.ftl"));

	for &(locale, path) in texts::MODULES {
		let language: Locale = locale.parse().unwrap();
		let module = language.ftl_bytes(path, bytes).unwrap();
		assert_eq!(module, EMBEDDED.read(locale, path).unwrap().as_ref());
	}

	let es = Locale::Es;
	let menu = Menu::new(es, es.ftl_bytes(Menu::PATH, bytes).unwrap()).unwrap();
	let hud = Hud::new(es, es.ftl_bytes(Hud::PATH, bytes).unwrap()).unwrap();
	assert_eq!(menu.msg_title(), "Title");
	assert_eq!(hud.msg_title(), "Estado");
	assert!(es.ftl_bytes(Hud::PATH, &[]).is_none());
	assert!(es.ftl_bytes("missing.ftl", bytes).is_none());
	assert!(
		"es-AR"
			.parse::<Locale>()
			.unwrap()
			.ftl_bytes(Hud::PATH, bytes)
			.is_none()
	);
}

#[deny(unused_imports)]
mod inferred {
	l10n::translations!(mod texts);

	pub(super) fn prompt_prefix() -> String {
		// No named payload import: its generated re-export must not warn.
		texts::Translations::from_manifest(texts::Locale::En, &texts::embed_manifest!())
			.unwrap()
			.presentation()
			.hud()
			.msg_prompt()
			.s0
	}
}

mod fixture {
	use l10n::translations;

	// Local names must not capture the macro's absolute dependency imports.
	mod fluent_typed {}
	mod fluent_syntax {}
	mod std {}

	translations!(
		/// Nested, restricted module using a renamed macro dependency.
		pub(super) mod texts;
	);

	translations!(
		#[cfg(any())]
		mod texts
	);
}

#[test]
fn loads_every_language_with_named_scopes_and_typed_arguments() {
	for (locale, title, greeting) in [
		(texts::Locale::En, "Status", "Hello, Ada!"),
		(texts::Locale::Es, "Estado", "¡Hola, Ada!"),
		(texts::Locale::Ru, "Статус", "Привет, Ada!"),
	] {
		let translations: texts::Translations = load(locale).unwrap();
		let presentation: &texts::Presentation = translations.presentation();
		let hud: &texts::presentation::Hud = presentation.hud();
		let actual = translations.ui().msg_greeting("Ada");

		assert_eq!(hud.msg_title(), title);
		assert_eq!(actual.replace(['\u{2068}', '\u{2069}'], ""), greeting);
		assert_eq!(translations.r#type().msg_title(), title);
	}
}

#[test]
fn file_contracts_load_the_same_hud_without_opening_a_toml_file() {
	let config = EMBEDDED.config().clone();
	let origin = "assets/localizations/absent.toml";
	assert!(!std::path::Path::new(origin).exists());

	let generated = texts::manifest();
	assert_eq!(generated.config(), &config);
	assert_eq!(generated.path_origin(), Some(l10n::PathOrigin::Package));
	assert_eq!(
		generated.file_path(),
		Some(std::path::Path::new(texts::MANIFEST_PATH))
	);
	assert!(generated.embedded_modules().is_none());

	for manifest in [
		generated,
		l10n::LocalizationManifest::from_package(config.clone(), origin).unwrap(),
		l10n::LocalizationManifest::from_config(config, origin),
	] {
		let hud = texts::presentation::Hud::from_manifest(texts::Locale::Es, &manifest).unwrap();

		assert_eq!(hud.msg_title(), "Estado");
	}
}

#[test]
fn structured_results_keep_their_original_public_path() {
	for (locale, prefix) in [
		(texts::Locale::En, "Press"),
		(texts::Locale::Es, "Pulsa"),
		(texts::Locale::Ru, "Нажми"),
	] {
		let translations = load(locale).unwrap();
		let prompt: texts::presentation::HudPrompt = translations.presentation().hud().msg_prompt();

		assert!(prompt.s0.starts_with(prefix));
	}

	assert!(inferred::prompt_prefix().starts_with("Press"));
}

#[test]
fn supports_renamed_macro_dependency_nested_visibility_and_attributes() {
	let translated: fixture::texts::Translations = fixture::texts::Translations::from_manifest(
		fixture::texts::Locale::Es,
		&fixture::texts::embed_manifest!(),
	)
	.unwrap();
	let hud: &fixture::texts::presentation::Hud = translated.presentation().hud();

	assert_eq!(hud.msg_title(), "Estado");
	assert_eq!(fixture::texts::MODULES, texts::MODULES);
}

#[test]
fn embedded_startup_language_matches_the_generated_metadata() {
	let startup = texts::Locale::default();

	assert_eq!(texts::SOURCE_LANGUAGE, "en");
	assert_eq!(texts::Locale::SOURCE.as_ref(), texts::SOURCE_LANGUAGE);
	assert_eq!(startup.as_ref(), texts::DEFAULT_LANGUAGE);
	assert_eq!(
		crate::EMBEDDED.config().default_language,
		texts::DEFAULT_LANGUAGE
	);
	assert_eq!(load(startup).unwrap().locale(), startup);
}

#[test]
fn checked_loading_preserves_the_generated_contract() {
	for locale in [texts::Locale::En, texts::Locale::Es, texts::Locale::Ru] {
		let files = files(locale);
		let modules: Vec<_> = files
			.iter()
			.map(|(path, source)| (path.as_str(), source.as_str()))
			.collect();
		let external = texts::Translations::from_modules(locale, &modules).unwrap();

		assert_eq!(
			external.ui().msg_greeting("Ada"),
			load(locale).unwrap().ui().msg_greeting("Ada")
		);
		assert!(texts::Translations::from_modules(locale, &modules[..1]).is_err());

		let mut invalid = modules;
		let ui = invalid
			.iter_mut()
			.find(|(path, _)| *path == "ui.ftl")
			.unwrap();
		ui.1 = "greeting = Missing contract: { $unknown }";

		assert!(texts::Translations::from_modules(locale, &invalid).is_err());
	}
}

#[test]
fn owned_virtual_modules_load_without_files_and_outlive_their_input_buffers() {
	// A decoded archive/index can supply these same owned strings. No filesystem,
	// Bevy source prefix or archive-specific dependency belongs in generated parsing.
	let mut files = files(texts::Locale::En);
	let hud = files.get_mut("presentation/hud.ftl").unwrap();
	*hud = hud.replacen("title = Status", "title = External status", 1);
	let mut current = load(texts::Locale::En).unwrap();
	let borrowed: Vec<_> = files
		.iter()
		.rev()
		.map(|(path, source)| (path.as_str(), source.as_str()))
		.collect();
	let candidate = texts::Translations::from_modules(texts::Locale::En, &borrowed).unwrap();
	assert_eq!(current.presentation().hud().msg_title(), "Status");
	current = candidate;
	drop(borrowed);

	// A malformed next candidate cannot mutate the independently owned snapshot.
	files.insert("ui.ftl".into(), "greeting = { $unknown }".into());
	let borrowed: Vec<_> = files
		.iter()
		.map(|(path, source)| (path.as_str(), source.as_str()))
		.collect();
	assert!(texts::Translations::from_modules(texts::Locale::En, &borrowed).is_err());
	drop(borrowed);
	drop(files);
	assert_eq!(current.presentation().hud().msg_title(), "External status");
	assert!(current.ui().msg_greeting("Ada").contains("Ada"));
}

fn files(locale: texts::Locale) -> std::collections::BTreeMap<String, String> {
	let manifest = texts::embed_manifest!();
	texts::MODULES
		.iter()
		.filter(|(language, _)| *language == locale.as_ref())
		.map(|(_, path)| {
			(
				(*path).into(),
				String::from_utf8(manifest.read(locale.as_ref(), path).unwrap().into_owned())
					.unwrap(),
			)
		})
		.collect()
}

#[test]
fn independent_leaf_loading_is_checked_by_default_and_owns_its_input() {
	let source = b"title = External status\n".to_vec();
	let title = texts::Type::new(texts::Locale::En, source.as_slice()).unwrap();
	drop(source);
	assert_eq!(title.locale(), texts::Locale::En);
	assert_eq!(texts::Type::PATH, "type.ftl");
	assert_eq!(title.msg_title(), "External status");
	assert!(texts::Type::validate(b"other = valid but incompatible\n").is_err());
	assert!(texts::Type::new(texts::Locale::En, b"other = valid but incompatible\n").is_err());
	assert!(
		texts::Type::new_unchecked(texts::Locale::En, b"other = valid but incompatible\n").is_ok()
	);
	assert!(texts::Type::new_unchecked(texts::Locale::En, [255]).is_err());
	assert!(texts::Type::new_unchecked(texts::Locale::En, b"title = {\n").is_err());
}

#[test]
fn unchecked_complete_loading_still_requires_exact_inventory() {
	let files = files(texts::Locale::En);
	let mut modules: Vec<_> = files
		.iter()
		.map(|(path, source)| (path.as_str(), source.as_str()))
		.collect();
	assert!(texts::Translations::validate_modules(&modules).is_ok());
	assert!(texts::Translations::from_modules_unchecked(texts::Locale::En, &modules[..1]).is_err());
	modules.push(modules[0]);
	assert!(matches!(
		texts::Translations::from_modules_unchecked(texts::Locale::En, &modules),
		Err(texts::LoadError::DuplicateModule {
			locale: Some(texts::Locale::En),
			..
		})
	));
	modules.pop();
	modules.push(("unknown.ftl", "title = Unknown\n"));
	assert!(matches!(
		texts::Translations::from_modules_unchecked(texts::Locale::En, &modules),
		Err(texts::LoadError::UnexpectedModule {
			locale: Some(texts::Locale::En),
			..
		})
	));
}

#[test]
fn all_language_loading_requires_complete_inputs_and_preserves_locales() {
	let owned: Vec<_> = texts::Locale::iter()
		.map(|&locale| (locale, files(locale)))
		.collect();
	let modules: Vec<_> = owned
		.iter()
		.flat_map(|(locale, files)| {
			files
				.iter()
				.map(move |(path, source)| (*locale, path.as_str(), source.as_str()))
		})
		.collect();
	let all = texts::Translations::load_all(&modules).unwrap();
	let unchecked = texts::Translations::load_all_unchecked(&modules).unwrap();
	assert_eq!(all.len(), texts::Locale::iter().len());
	assert_eq!(unchecked.len(), all.len());

	for &locale in texts::Locale::iter() {
		assert_eq!(all[&locale].locale(), locale);
	}

	let incomplete: Vec<_> = modules
		.iter()
		.copied()
		.filter(|(locale, _, _)| *locale != texts::Locale::Es)
		.collect();
	assert!(matches!(
		texts::Translations::load_all(&incomplete),
		Err(texts::LoadError::MissingLocales(_))
	));
}

#[test]
fn inventory_errors_retain_the_failed_locale_in_all_language_loading() {
	let owned: Vec<_> = texts::Locale::iter()
		.map(|&locale| (locale, files(locale)))
		.collect();
	let modules: Vec<_> = owned
		.iter()
		.flat_map(|(locale, files)| {
			files
				.iter()
				.map(move |(path, source)| (*locale, path.as_str(), source.as_str()))
		})
		.collect();
	let target = texts::Locale::Es;
	let incomplete: Vec<_> = modules
		.iter()
		.copied()
		.filter(|(locale, path, _)| !(*locale == target && *path == "type.ftl"))
		.collect();
	let mut duplicate = modules.clone();
	duplicate.push(
		*modules
			.iter()
			.find(|(locale, path, _)| *locale == target && *path == "type.ftl")
			.unwrap(),
	);
	let mut unexpected = modules.clone();
	unexpected.push((target, "unknown.ftl", "title = Unknown\n"));

	for load in [
		texts::Translations::load_all,
		texts::Translations::load_all_unchecked,
	] {
		let error = load(&incomplete).err().unwrap();
		assert_eq!(error.to_string(), "es: missing modules: type.ftl");
		assert!(
			matches!(error, texts::LoadError::MissingModules { locale: Some(locale), paths } if locale == target && paths == ["type.ftl"])
		);
		let error = load(&duplicate).err().unwrap();
		assert_eq!(error.to_string(), "es: duplicate module: type.ftl");
		assert!(
			matches!(error, texts::LoadError::DuplicateModule { locale: Some(locale), path } if locale == target && path == "type.ftl")
		);
		let error = load(&unexpected).err().unwrap();
		assert_eq!(error.to_string(), "es: unexpected module: unknown.ftl");
		assert!(
			matches!(error, texts::LoadError::UnexpectedModule { locale: Some(locale), path } if locale == target && path == "unknown.ftl")
		);
	}

	let for_target = |entries: &[(texts::Locale, &str, &str)]| {
		let pairs: Vec<_> = entries
			.iter()
			.filter(|(locale, _, _)| *locale == target)
			.map(|(_, path, source)| (*path, *source))
			.collect();
		texts::Translations::validate_modules(&pairs).unwrap_err()
	};

	assert!(matches!(
		for_target(&incomplete),
		texts::LoadError::MissingModules { locale: None, .. }
	));
	assert!(matches!(
		for_target(&duplicate),
		texts::LoadError::DuplicateModule { locale: None, .. }
	));
	assert!(matches!(
		for_target(&unexpected),
		texts::LoadError::UnexpectedModule { locale: None, .. }
	));
}

#[test]
fn assembled_groups_share_ready_leaf_resources_and_reject_mixed_locales() {
	let english = load(texts::Locale::En).unwrap();
	let hud = english.presentation().hud().clone();
	let group = texts::Presentation::__from_parts(texts::Locale::En, hud.clone()).unwrap();
	assert!(std::ptr::eq(&**group.hud(), &*hud));
	assert!(texts::Presentation::__from_parts(texts::Locale::Es, hud).is_err());
}

#[test]
fn descriptors_belong_to_the_instance_and_preserve_typed_calls() {
	use l10n::ArgumentKind;

	for locale in [texts::Locale::En, texts::Locale::Es] {
		let catalog = load(locale).unwrap();
		let hud = catalog.presentation().hud();
		let tooltip = hud.dsc_title().tooltip;
		assert!(std::ptr::eq(hud, tooltip.owner()));
		assert_eq!(tooltip.info.key, "title");
		assert_eq!(tooltip.info.attribute, Some("tooltip"));
		assert!(tooltip.info.has_value());
		assert_eq!(tooltip.format(), hud.msg_title_tooltip());
		assert_eq!(tooltip.try_format().unwrap(), hud.msg_title_tooltip());
		let title = hud.dsc_title();
		assert!(std::ptr::eq(hud, title.owner()));
		assert_eq!(title.format(), hud.msg_title());
		let debug = format!("{title:?}");
		assert!(debug.contains("presentation/hud.ftl") && debug.contains("title"));
		assert!(!debug.contains(&title.format()));

		let group = hud.dsc_action();
		assert!(!group.info.has_value());
		assert!(group.info.attribute.is_none());
		assert!(group.info.arguments.is_empty() && group.info.elements.is_empty());
		assert_eq!(group.clone.format(), hud.msg_action_clone());
		assert_eq!(group._format.format(), hud.msg_action_format());
		assert_eq!(group.r#type.format(), hud.msg_action_type());
		let greeting = catalog.ui().dsc_greeting();
		assert_eq!(greeting.info.arguments.len(), 1);
		let arg = greeting.info.arguments[0];
		assert_eq!(
			(arg.name, arg.parameter, arg.kind),
			("name", "name", ArgumentKind::String)
		);
		assert_eq!(greeting.format("Ada"), catalog.ui().msg_greeting("Ada"));
		assert_eq!(
			greeting.try_format("Ada").unwrap(),
			catalog.ui().msg_greeting("Ada")
		);
		assert_eq!(
			greeting.format(String::from("Lin")),
			catalog.ui().msg_greeting("Lin")
		);
		let prompt = hud.dsc_prompt();
		assert_eq!(prompt.info.elements.len(), 1);
		assert_eq!(prompt.info.elements[0].name, "icon");
		assert!(!prompt.info.elements[0].is_term);
		let value: texts::presentation::HudPrompt = prompt.format();
		let direct = hud.msg_prompt();
		assert_eq!(prompt.try_format().unwrap(), direct);
		assert_eq!((value.s0, value.s1), (direct.s0, direct.s1));
	}
}

#[test]
fn descriptors_report_lookup_and_formatting_errors_at_the_call_site() {
	use l10n::fluent_typed::L10nError;
	use texts::{Locale::En, presentation::Hud};

	let hud = Hud::new_unchecked(En, "title = Dashboard\n").unwrap();
	assert_eq!(hud.dsc_title().try_format().unwrap(), "Dashboard");
	let published = load(En).unwrap();
	let previous = published.presentation().hud();
	let tooltip = hud
		.dsc_title()
		.tooltip
		.try_format()
		.unwrap_or_else(|_| previous.msg_title_tooltip());
	assert_eq!(tooltip, previous.msg_title_tooltip());
	assert!(matches!(
		hud.dsc_title().tooltip.try_format(),
		Err(L10nError::AttributeNotFound { id, attribute }) if id == "title" && attribute == "tooltip"
	));
	assert!(matches!(
		hud.dsc_prompt().try_format(),
		Err(L10nError::MessageNotFound { id }) if id == "prompt"
	));

	let ui = texts::Ui::new_unchecked(En, "greeting = Hello, { $who }!\n").unwrap();
	assert!(matches!(
		ui.dsc_greeting().try_format("Ada"),
		Err(L10nError::Format { id, attribute: None, errors }) if id == "greeting" && !errors.is_empty()
	));

	let hud = Hud::new_unchecked(
		En,
		"title =\n    .tooltip = { $missing }\nprompt = No icon\n",
	)
	.unwrap();
	assert!(matches!(
		hud.dsc_title().try_format(),
		Err(L10nError::MessageHasNoValue { id }) if id == "title"
	));
	assert!(matches!(
		hud.dsc_title().tooltip.try_format(),
		Err(L10nError::Format { id, attribute: Some(attr), errors })
			if id == "title" && attr == "tooltip" && !errors.is_empty()
	));
	assert!(matches!(
		hud.dsc_prompt().try_format(),
		Err(L10nError::Format { id, attribute: None, errors }) if id == "prompt" && !errors.is_empty()
	));
}

#[test]
fn loading_uses_the_correct_descriptor_before_the_first_success() {
	use texts::Locale::{Es, EsMx};
	for (locale, prefix) in [(Es, ""), (EsMx, "### Installed\n\n")] {
		let errors = [
			("profile.ftl", "name", "who"),
			("menu.ftl", "label", "what"),
		]
		.map(|(path, expected, actual)| {
			let manifest = EMBEDDED;
			let bytes = manifest.read(locale.as_ref(), path).unwrap();
			let source = String::from_utf8(bytes.into_owned()).unwrap();
			let bad = format!("{prefix}title = Perfil\n    .tooltip = ¡Hola, {{ ${actual} }}!\n");
			let error = if path == "profile.ftl" {
				texts::Profile::new(locale, bad.clone()).unwrap_err()
			} else {
				texts::Menu::new(locale, bad.clone()).unwrap_err()
			};
			let Some(l10n::SchemaError::Mismatches(changes)) = error.schema_error() else {
				panic!("{error}")
			};
			let [change] = changes.as_slice() else {
				panic!("{changes:?}")
			};
			assert_eq!(change.key, "title.tooltip");
			let token = &change.unexpected[0];
			assert_eq!(&bad[token.range.clone()], format!("${actual}"));
			assert_eq!(token.line, if prefix.is_empty() { 2 } else { 4 });
			assert!(error.to_string().contains(&format!("{locale}/{path}")));
			assert!(error.to_string().contains(&format!("${expected} (String)")));
			(change.info.unwrap(), source)
		});
		let [(profile, profile_ftl), (menu, menu_ftl)] = errors;
		assert!(std::ptr::eq(
			profile,
			texts::Profile::new(locale, profile_ftl)
				.unwrap()
				.dsc_title()
				.tooltip
				.info
		));
		assert!(std::ptr::eq(
			menu,
			texts::Menu::new(locale, menu_ftl)
				.unwrap()
				.dsc_title()
				.tooltip
				.info
		));
	}

	let error = texts::Profile::validate(b"unexpected = Title\n").unwrap_err();
	let Some(l10n::SchemaError::Mismatches(changes)) = error.schema_error() else {
		panic!("{error}")
	};
	assert!(
		changes
			.iter()
			.any(|d| d.key == "unexpected" && d.info.is_none())
	);
	assert!(
		changes
			.iter()
			.any(|d| d.key == "title.tooltip" && d.missing_key && d.unexpected.is_empty())
	);
}

#[allow(dead_code, clippy::derivable_impls, clippy::too_many_arguments)]
mod external {
	use l10n as __fluent_codegen;
	use l10n::fluent_typed;

	include!(concat!(env!("OUT_DIR"), "/external/translations.rs"));

	mod package;
	mod partial;
}

#[test]
fn external_locale_recognition_preserves_the_compiled_inventory() {
	use external::Locale;
	use std::collections::HashSet;

	fn copied<T: Copy>(value: T) -> T {
		value
	}

	let region = "es-ar".parse::<Locale>().unwrap();
	let normalized = "ES-AR".parse::<Locale>().unwrap();
	assert!(matches!(
		region, Locale::Custom(tag) if tag.as_ref() == "es-AR" && tag.to_string() == "es-AR"
	));
	assert_eq!(region, normalized);
	assert_eq!(copied(region).as_ref(), "es-AR");
	assert_eq!(region.to_string(), "es-AR");
	assert_eq!("EN".parse::<Locale>().unwrap(), Locale::En);
	assert_eq!(HashSet::from([region, normalized, Locale::Es]).len(), 2);
	assert_eq!(Locale::default(), Locale::Es);
	assert_eq!(Locale::iter().as_slice(), &[Locale::En, Locale::Es]);

	for invalid in ["", "es--AR", "../es", "es/AR", "é"] {
		assert!(invalid.parse::<Locale>().is_err(), "{invalid}");
	}

	let boundary = "en-Latn-US-aaaaa-bbbbb-cccccc-ddddd";
	let longer = format!("{boundary}d");
	assert_eq!(boundary.len(), 35);
	assert_eq!(longer.len(), 36);
	assert_eq!(
		longer
			.parse::<l10n::fluent_typed::prelude::LanguageIdentifier>()
			.unwrap()
			.to_string(),
		longer
	);
	assert_eq!(boundary.parse::<Locale>().unwrap().as_ref(), boundary);
	assert!(longer.parse::<Locale>().is_err());
}
