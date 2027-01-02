use super::{LoadError, Locale, LocalizationManifest, ManifestError, Menu, Translations, Ui, ui};
use std::fs;
use ui::screens::Hud;

const MENU: &str = "play = Empezar
settings = Ajustes
welcome = Buenas, { $name }
banner = { welcome }
status = { banner }
";
const HUD: &str = "title = Fichas
    .tooltip = { $amount } fichas
";
const PACKAGE: [(&str, &str); 2] = [(Hud::PATH, HUD), (Menu::PATH, MENU)];

fn region() -> Locale {
	"es-AR".parse().unwrap()
}

#[test]
fn external_schema_is_independent_of_the_main_catalog() {
	assert_eq!(Locale::iter().as_slice(), &[Locale::En, Locale::Es]);
	assert_eq!(Locale::default(), Locale::Es);
	assert_eq!(super::MODULES.len(), 4);
}

#[test]
fn package_paths_are_relative_to_the_language_even_in_a_nested_group() {
	let locale = region();
	let menu = Menu::new(locale, MENU).unwrap();
	let hud = Hud::new(locale, HUD).unwrap();
	let screens = ui::Screens::from_modules(locale, &PACKAGE[..1]).unwrap();
	let ui = Ui::from_modules(locale, &PACKAGE[..1]).unwrap();
	let app = Translations::from_modules(locale, &PACKAGE).unwrap();

	assert_eq!(menu.msg_play(), "Empezar");
	assert_eq!(app.menu().msg_play(), menu.msg_play());

	for leaf in [
		&hud,
		screens.hud(),
		ui.screens().hud(),
		app.ui().screens().hud(),
	] {
		assert_eq!(leaf.locale(), locale);
		assert_eq!(leaf.msg_title(), "Fichas");
	}

	assert!(matches!(
		Ui::from_modules(locale, &PACKAGE),
		Err(LoadError::UnexpectedModule { path, .. }) if path == Menu::PATH
	));
	assert!(matches!(
		ui::Screens::from_modules(locale, &[("hud.ftl", HUD)]),
		Err(LoadError::UnexpectedModule { path, .. }) if path == "hud.ftl"
	));
	assert!(matches!(
		Translations::from_modules(locale, &[PACKAGE[0], PACKAGE[0]]),
		Err(LoadError::DuplicateModule { path, .. }) if path == Hud::PATH
	));
	let checked = Ui::__from_selected_partial_parts(Locale::Es, screens.__as_partial());
	assert_eq!(checked.locale(), Locale::Es);
	assert_eq!(checked.screens().hud().locale(), locale);

	assert!(matches!(
		Ui::__from_partial_parts(Locale::Es, screens.__as_partial()),
		Err(LoadError::LocaleMismatch)
	));

	let selected = Ui::__from_selected_parts(Locale::Es, screens.clone());
	assert_eq!(selected.locale(), Locale::Es);
	assert_eq!(selected.screens().hud().locale(), locale);

	assert!(matches!(
		Ui::__from_parts(Locale::Es, screens),
		Err(LoadError::LocaleMismatch)
	));
}

#[test]
fn a_complete_file_delivery_only_needs_the_requested_language() {
	let locale = region();
	let embedded = super::embed_manifest!();
	let nonce = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.unwrap()
		.as_nanos();
	let root = std::env::temp_dir().join(format!("fluent-package-{}-{nonce}", std::process::id()));
	fs::create_dir(&root).unwrap();
	let language = root.join(locale.as_ref());
	fs::create_dir_all(language.join("ui/screens")).unwrap();
	let files =
		LocalizationManifest::from_config(embedded.config().clone(), root.join("unused.toml"));

	fs::write(language.join(Hud::PATH), HUD).unwrap();
	let screens = ui::Screens::from_manifest(locale, &files).unwrap();
	let ui = Ui::from_manifest(locale, &files).unwrap();
	assert_eq!(screens.hud().msg_title(), "Fichas");
	assert_eq!(ui.screens().hud().msg_title(), "Fichas");

	let missing = Translations::from_manifest(locale, &files).unwrap_err();
	assert!(matches!(
		missing,
		LoadError::Manifest(ManifestError::Io { path, .. }) if path == language.join(Menu::PATH)
	));

	fs::write(language.join(Menu::PATH), MENU).unwrap();
	let app = Translations::from_manifest(locale, &files).unwrap();
	let menu = Menu::from_manifest(locale, &files).unwrap();
	fs::remove_dir_all(root).unwrap();
	assert_eq!(menu.msg_play(), "Empezar");
	assert_eq!(app.menu().msg_play(), menu.msg_play());
	assert_eq!(
		app.ui().screens().hud().msg_title(),
		screens.hud().msg_title()
	);
	assert_eq!(app.locale(), locale);

	for (failure, expected) in [
		(
			Menu::from_manifest(locale, &embedded).unwrap_err(),
			Menu::PATH,
		),
		(Ui::from_manifest(locale, &embedded).unwrap_err(), Hud::PATH),
		(
			Translations::from_manifest(locale, &embedded).unwrap_err(),
			Menu::PATH,
		),
	] {
		assert!(matches!(
			failure,
			LoadError::Manifest(ManifestError::MissingModule { locale, path })
				if locale == "es-AR" && path == expected
		));
	}
}

#[test]
fn load_all_includes_external_deliveries_and_still_requires_compiled_locales() {
	let embedded = super::embed_manifest!();
	let mut triples: Vec<_> = embedded
		.embedded_modules()
		.unwrap()
		.iter()
		.map(|&(tag, path, source)| {
			(
				tag.parse::<Locale>().unwrap(),
				path,
				std::str::from_utf8(source).unwrap(),
			)
		})
		.collect();

	let locale = region();
	triples.push((locale, Hud::PATH, HUD));

	for load in [Translations::load_all, Translations::load_all_unchecked] {
		assert!(matches!(
			load(&triples),
			Err(LoadError::MissingModules { locale: Some(found), paths })
				if found == locale && paths == [Menu::PATH]
		));
	}

	triples.push(("ES-ar".parse().unwrap(), Menu::PATH, MENU));

	for load in [Translations::load_all, Translations::load_all_unchecked] {
		let all = load(&triples).unwrap();

		assert_eq!(all.len(), 3);
		assert_eq!(all[&Locale::En].menu().msg_play(), "Play");
		assert_eq!(all[&Locale::Es].menu().msg_play(), "Jugar");
		assert_eq!(all[&locale].menu().msg_play(), "Empezar");
		assert_eq!(Locale::iter().len(), 2);
	}

	triples.push((locale, Menu::PATH, MENU));
	assert!(matches!(
		Translations::load_all(&triples),
		Err(LoadError::DuplicateModule { locale: Some(id), path }) if id == locale && path == Menu::PATH
	));
	triples.pop();

	triples.retain(|(language, _, _)| *language != Locale::Es);

	for load in [Translations::load_all, Translations::load_all_unchecked] {
		assert!(matches!(
			load(&triples),
			Err(LoadError::MissingLocales(missing)) if missing == [Locale::Es]
		));
	}
}

#[test]
fn typed_delivery_conflicts_exclude_dependents_but_keep_independent_messages() {
	let input = |mark: &str| MENU.replace("welcome =", &format!("{mark}\nwelcome ="));

	for valid in [
		"# @arg $name (String)",
		"# @arg $name - description",
		"# Note @arg $name (Number)",
		"# @arg $name (Number)\n",
	] {
		let marked = input(valid);
		Menu::new(region(), marked.clone()).unwrap();
		assert!(
			Menu::new_partial(region(), marked)
				.unwrap()
				.report()
				.is_empty()
		);
	}

	for mark in [
		"# @arg $name (Number)",
		"# @arg $name (Numbr)",
		"# @arg $name (String)\n# @arg $name (String)",
		"# @arg .other $name (String)",
		"# @arg $unknown (String)",
	] {
		let marked = input(mark);
		let failure = Menu::new(region(), marked.clone()).unwrap_err();
		let cause = failure.schema_error().unwrap().to_string();
		assert!(
			cause.contains("welcome") && cause.contains("@arg"),
			"{cause}"
		);

		let menu = Menu::new_partial(region(), marked.clone()).unwrap();

		assert_eq!(menu.dsc_play().try_format().unwrap(), "Empezar");
		assert!(menu.dsc_welcome().try_format("Ada").is_err());
		assert!(menu.dsc_status().try_format("Ada").is_err());
		let issue = &menu.report().issues()[0];
		assert!(marked[issue.range.clone().unwrap()].starts_with("# @arg"));
		assert_eq!(issue.cause.to_string(), cause);
	}
}
