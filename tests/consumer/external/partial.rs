use super::{Locale, Menu, Partial, Translations, Ui, ui};
use l10n::{FormatError, ModuleLoadError, fluent_typed::L10nError};
use std::error::Error;

const OLD: &str = "play = Empezar
welcome = Bienvenido
banner = { welcome }
status = { banner }
";

struct MustNotConvert;

impl AsRef<str> for MustNotConvert {
	fn as_ref(&self) -> &str {
		panic!("excluded arguments must not be converted")
	}
}

#[test]
fn an_old_menu_excludes_dependents_before_converting_arguments() {
	let locale = "es-AR".parse().unwrap();
	assert!(Menu::new(locale, OLD).is_err());
	assert!(Menu::__accept(locale, OLD, false).is_err());

	let (full, menu) = Menu::__accept(locale, OLD, true).unwrap();
	assert!(full.is_none());
	assert_eq!(menu.report().path(), Menu::PATH);
	assert_eq!(menu.dsc_play().try_format().unwrap(), "Empezar");
	assert_eq!(menu.dsc_settings().info.key, "settings");
	assert!(menu.dsc_settings().try_format().is_err());

	for (key, error) in [
		(
			"welcome",
			menu.dsc_welcome().try_format(MustNotConvert).unwrap_err(),
		),
		(
			"banner",
			menu.dsc_banner().try_format(MustNotConvert).unwrap_err(),
		),
		(
			"status",
			menu.dsc_status().try_format(MustNotConvert).unwrap_err(),
		),
	] {
		assert!(error.l10n_error().is_none());
		let FormatError::Excluded(ref excluded) = error else {
			panic!("{error}")
		};
		assert_eq!(excluded.path, Menu::PATH);
		assert_eq!(excluded.key, key);
		assert!(excluded.attribute.is_none());
		assert!(error.source().unwrap().is::<l10n::ExcludedMessage>());
		let issue = excluded.issues().next().unwrap();
		assert_eq!(issue.key, "welcome");
		assert!(issue.dependents.iter().any(|name| name == "status"));
		assert_eq!(&OLD[issue.range.clone().unwrap()], "welcome");
	}
}

#[test]
fn an_obsolete_definition_is_local_but_dangling_references_reject_the_file() {
	let old = "play = Empezar\nold-title = Menú\nbanner = { old-title }\nstatus = { banner }\n";
	let menu: Partial<Menu> = Menu::new_partial(Locale::Es, old).unwrap();
	assert_eq!(menu.dsc_play().try_format().unwrap(), "Empezar");
	let error = menu.dsc_status().try_format("Ada").unwrap_err();
	let FormatError::Excluded(excluded) = error else {
		panic!()
	};
	assert!(excluded.issues().any(|issue| issue.key == "old-title"));
	assert!(
		menu.report()
			.issues()
			.iter()
			.any(|issue| issue.key == "old-title")
	);
	assert!(Menu::new_partial(Locale::Es, old.replace("old-title = Menú\n", "")).is_err());
}

#[test]
fn structural_failures_and_empty_remainders_never_expose_views() {
	let deep = format!("play = {}1{}\n", "{ ".repeat(5000), " }".repeat(5000));
	assert!(Menu::new_partial(Locale::En, &*deep).is_err());
	assert!(Menu::new_unchecked(Locale::En, deep).is_err());

	for broken in [
		"play = A\nplay = B\n",
		"play = A\n-hidden = { -hidden }\n",
		"play = A\n-hidden = { -absent }\n",
		"play = A\n-hidden = { 1 ->\n    [1] OK\n   *[other] { missing }\n}\n",
		"play = A\n-hidden = {\n",
		"play = A\n-hidden = OK\n    .a = A\n    .a = B\n",
		"obsolete = Gone\n",
	] {
		assert!(Menu::new_partial(Locale::En, broken).is_err(), "{broken}");
	}

	let invalid = Menu::new_partial(Locale::Es, b"play = \xff").unwrap_err();
	assert_eq!(invalid.utf8_error().unwrap().valid_up_to(), 7);
	let empty = Menu::new_partial(Locale::Es, "").unwrap_err();
	assert!(empty.schema_error().is_some());
	assert!(matches!(
		empty.l10n_error(),
		Some(L10nError::Validation { .. })
	));
	assert!(matches!(
		empty,
		super::LoadError::Module {
			source: ModuleLoadError::NoUsableMessages(_),
			..
		}
	));
}

#[test]
fn complete_and_partial_views_keep_their_own_typed_navigation() {
	let locale = Locale::Es;
	let embedded = super::embed_manifest!();
	let app = Translations::from_manifest(locale, &embedded).unwrap();
	let view: Partial<Translations> = app.__as_partial();
	assert_eq!(
		view.menu().dsc_play().try_format().unwrap(),
		app.menu().msg_play()
	);
	assert_eq!(view.ui().screens().hud().locale(), locale);

	let bytes = embedded.read("es", Menu::PATH).unwrap();
	let (full, limited) = Menu::__accept(locale, bytes.as_ref(), true).unwrap();
	assert!(limited.report().is_empty());
	assert_eq!(
		limited.dsc_welcome().try_format("Ada").unwrap(),
		full.unwrap().msg_welcome("Ada")
	);

	let hud = view.ui().screens().hud().clone();
	let screens = ui::Screens::__from_partial_parts(locale, hud).unwrap();
	assert!(Ui::__from_partial_parts(Locale::En, screens.clone()).is_err());
	let ui = Ui::__from_partial_parts(locale, screens).unwrap();
	let menu = Menu::new_partial(locale, OLD).unwrap();
	let group = Translations::__from_partial_parts(locale, menu, ui).unwrap();
	assert_eq!(group.menu().dsc_play().try_format().unwrap(), "Empezar");
}

#[test]
fn an_attribute_only_message_can_be_the_only_survivor() {
	use crate::texts::{Locale, presentation::Hud};

	let source = "title = Sin ayuda\naction =\n    .clone = Copiar\n    .format = Formato\n    .type = Tipo\n";
	let hud = Hud::new_partial(Locale::Es, source).unwrap();
	assert!(hud.dsc_title().try_format().is_err());
	let error = hud.dsc_title().tooltip.try_format().unwrap_err();
	let FormatError::Excluded(excluded) = error else {
		panic!()
	};
	assert_eq!(excluded.key, "title");
	assert_eq!(excluded.attribute, Some("tooltip"));
	assert!(std::ptr::eq(hud.dsc_title().tooltip.owner(), &hud));
	assert_eq!(hud.dsc_action().clone.try_format().unwrap(), "Copiar");
}

#[test]
fn partial_reports_retain_the_fluent_validation_error() {
	let many = "{ -x }".repeat(101);
	let source = format!("play = Empezar\nsettings = {many}\n-x = OK\n");
	let menu = Menu::new_partial(Locale::Es, source).unwrap();
	let error = menu.dsc_settings().try_format().unwrap_err();
	assert!(matches!(
		error.l10n_error(),
		Some(L10nError::Validation { .. })
	));
	assert_eq!(menu.dsc_play().try_format().unwrap(), "Empezar");
}

#[test]
fn a_broken_term_is_local_to_accessors_that_cannot_provide_its_arguments() {
	let source =
		"play = Empezar\nsettings = { -outer(x: 1) }\n-outer = { -inner } { $x }\n-inner = OK\n";
	let menu = Menu::new_partial(Locale::Es, source).unwrap();
	assert_eq!(menu.dsc_play().try_format().unwrap(), "Empezar");

	let error = menu.dsc_settings().try_format().unwrap_err();
	let FormatError::Excluded(ref excluded) = error else {
		panic!("{error}")
	};
	let issue = excluded
		.issues()
		.find(|issue| issue.key == "-outer")
		.unwrap();
	assert_eq!(issue.dependents, ["settings"]);
	assert_eq!(&source[issue.range.clone().unwrap()], "-outer");
	assert!(matches!(
		error.l10n_error(),
		Some(L10nError::Validation { .. })
	));
}

#[test]
fn a_second_failure_when_rechecking_the_remaining_contracts_rejects_the_file() {
	// In 0.11.0 the resolver stops at the depth limit while visiting play.
	// A shared suffix can then look valid to settings in the same pass.
	let mut source = String::from("play = { -t0 }\nsettings = { -t99 }\n");
	for i in 0..101 {
		source.push_str(&format!("-t{i} = {{ -t{} }}\n", i + 1));
	}
	source.push_str("-t101 = { UNKNOWN() }\n");

	let error = Menu::new_partial(Locale::Es, source).unwrap_err();
	let Some(L10nError::Validation { violations }) = error.l10n_error() else {
		panic!("{error:?}");
	};
	assert!(violations.iter().any(|v| matches!(
		v, l10n::fluent_typed::ContractViolation::UnknownFunction { referenced_from, .. }
		if referenced_from == "-t101"
	)));
}

#[test]
fn renamed_arguments_remain_traceable_until_a_replacement_is_accepted() {
	let source = OLD.replace("Bienvenido", "Bienvenido { $nombre }");
	let previous = Menu::new_partial(Locale::Es, source.clone()).unwrap();
	let error = previous
		.dsc_status()
		.try_format(MustNotConvert)
		.unwrap_err();
	let FormatError::Excluded(ref excluded) = error else {
		panic!("{error}")
	};
	let issue = excluded
		.issues()
		.find(|issue| matches!(&issue.cause, ModuleLoadError::Schema(_)))
		.unwrap();
	assert_eq!(&source[issue.range.clone().unwrap()], "$nombre");
	assert_eq!(issue.key, "welcome");

	let repaired = source.replace("$nombre", "$name") + "settings = Ajustes\n";
	let (full, checked) = Menu::__accept(Locale::Es, repaired, true).unwrap();
	assert_eq!(
		checked.dsc_status().try_format("Ada").unwrap(),
		full.unwrap().msg_status("Ada")
	);
	assert!(previous.dsc_status().try_format(MustNotConvert).is_err());
	assert!(!error.to_string().contains("Bienvenido"));
}

#[test]
fn an_obsolete_key_can_exclude_callers_through_a_term_in_an_unselected_branch() {
	let source = "play = Empezar\nold = Hola\nsettings = { -local }\n-local = { 1 ->\n    [1] OK\n   *[other] { old }\n}\n";
	let menu = Menu::new_partial(Locale::Es, source).unwrap();
	let error = menu.dsc_settings().try_format().unwrap_err();
	let FormatError::Excluded(excluded) = error else {
		panic!()
	};
	assert!(excluded.issues().any(|issue| issue.key == "old"));
	assert_eq!(menu.dsc_play().try_format().unwrap(), "Empezar");
}

#[test]
fn an_obsolete_key_without_callers_keeps_every_expected_message() {
	let bytes = super::embed_manifest!()
		.read("en", Menu::PATH)
		.unwrap()
		.into_owned();
	let source = String::from_utf8(bytes).unwrap() + "\nretired = Quit\n";
	let (full, menu) = Menu::__accept(Locale::En, source, true).unwrap();
	assert!(full.is_none());
	assert_eq!(menu.report().issues().len(), 1);
	assert!(menu.report().issues()[0].dependents.is_empty());
	assert_eq!(menu.dsc_settings().try_format().unwrap(), "Settings");
	assert!(menu.dsc_status().try_format("Ada").unwrap().contains("Ada"));
}
