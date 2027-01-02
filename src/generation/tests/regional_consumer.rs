//! A separate runtime-only crate. Its build happens before any catalog updates.
use std::{fs, path::Path};

mod transports;

#[allow(dead_code)]
mod texts {
	use l10n as __fluent_codegen;
	use l10n::fluent_typed;
	include!("../generated/translations.rs");
}

#[allow(dead_code)]
mod terms {
	use l10n as __fluent_codegen;
	use l10n::fluent_typed;
	include!("../terms/translations.rs");
}

use texts::{Locale, Menu, Translations};

fn main() {
	let region = "ru-KZ".parse().unwrap();
	let file = "delivery/ru-KZ/menu.ftl";
	let bytes = fs::read(file).unwrap();
	texts::embed_manifest! { const SELECTED = Menu; }
	check_index(&SELECTED, "delivery");

	let embedded = SELECTED.read("ru-KZ", Menu::PATH).unwrap().into_owned();
	let expected = render(&Menu::from_manifest(region, &SELECTED).unwrap());
	assert_eq!(
		expected.clone().map(visible),
		[
			"Orbit",
			"Начать",
			"Открыть",
			"Выход",
			"Привет, Ada!",
			"Урожай: тутовник"
		]
	);

	let parent = Menu::from_manifest(Locale::Ru, &SELECTED).unwrap();
	assert_eq!(
		visible(parent.msg_harvest().to_string()),
		"Урожай: шелковица"
	);

	for payload in [
		embedded,
		fs::read(file).unwrap(),
		transports::archive("ru-KZ/menu.ftl"),
		transports::http("ru-KZ/menu.ftl"),
	] {
		assert_eq!(payload, bytes);
		assert_eq!(render(&checked(region, &payload)), expected);
	}

	isolated_file(region, &expected);

	let updated = fs::read("updated/ru-KZ/menu.ftl").unwrap();
	let mut changed = expected.clone();
	changed[4] = changed[4].replace("Привет", "Здравствуй");
	assert_eq!(render(&checked(region, &updated)), changed);

	let changed_term = fs::read("renamed-term/ru-KZ/menu.ftl").unwrap();
	let menu = checked(region, &changed_term);
	assert_eq!(visible(menu.msg_harvest().to_string()), "Урожай: шелковица");
	assert_eq!(
		render(&Menu::from_manifest(region, &SELECTED).unwrap()),
		expected
	);

	let renamed = fs::read("renamed/ru-KZ/menu.ftl").unwrap();
	assert!(std::str::from_utf8(&renamed).unwrap().contains("$player"));
	rejected(region, &renamed);

	for file in fs::read_dir("invalid").unwrap() {
		rejected(region, &fs::read(file.unwrap().path()).unwrap());
	}

	let root = std::env::args_os().nth(1).unwrap();
	term_cases(Path::new(&root));
}

fn check_index(manifest: &l10n::LocalizationManifest, directory: impl AsRef<Path>) {
	let entries = manifest.embedded_modules().unwrap();
	let expected = [
		("en", "menu.ftl"),
		("ru", "menu.ftl"),
		("ru-KZ", "menu.ftl"),
	];
	assert_eq!(entries.len(), expected.len());

	for ((locale, module, bytes), address) in entries.iter().zip(expected) {
		assert_eq!((*locale, *module), address);
		assert_eq!(
			fs::read(directory.as_ref().join(locale).join(module)).unwrap(),
			*bytes
		);
		assert_eq!(manifest.read(locale, module).unwrap().as_ref(), *bytes);
	}
}

fn checked(locale: Locale, bytes: &[u8]) -> Menu {
	Menu::validate(bytes).unwrap();
	let menu = Menu::new(locale, bytes).unwrap();
	let modules = [(Menu::PATH, std::str::from_utf8(bytes).unwrap())];
	Translations::validate_modules(&modules).unwrap();
	let catalog = Translations::from_modules(locale, &modules).unwrap();
	assert_eq!(render(catalog.menu()), render(&menu));
	menu
}

fn rejected(locale: Locale, bytes: &[u8]) {
	assert!(
		Menu::validate(bytes).is_err(),
		"{}",
		String::from_utf8_lossy(bytes)
	);
	assert!(Menu::new(locale, bytes).is_err());

	if let Ok(text) = std::str::from_utf8(bytes) {
		let modules = [(Menu::PATH, text)];
		assert!(Translations::validate_modules(&modules).is_err());
		assert!(Translations::from_modules(locale, &modules).is_err());
	}
}

fn render(menu: &Menu) -> [String; 6] {
	[
		menu.msg_product().to_string(),
		menu.msg_play().to_string(),
		menu.msg_play_tooltip().to_string(),
		menu.msg_quit().to_string(),
		menu.msg_welcome("Ada").to_string(),
		menu.msg_harvest().to_string(),
	]
}

fn visible(text: String) -> String {
	text.replace(['\u{2068}', '\u{2069}'], "")
}

fn isolated_file(locale: Locale, expected: &[String; 6]) {
	let manifest = l10n::LocalizationManifest::from_config(
		l10n::CatalogConfig {
			translations_directory: ".".into(),
			source_language: "en".into(),
			default_language: "ru".into(),
		},
		"only/localization.toml",
	);
	fs::create_dir_all("only/ru-KZ").unwrap();
	fs::copy("delivery/ru-KZ/menu.ftl", "only/ru-KZ/menu.ftl").unwrap();
	let catalog = Translations::from_manifest(locale, &manifest).unwrap();
	assert_eq!(&render(catalog.menu()), expected);
	let menu = Menu::from_manifest(locale, &manifest).unwrap();
	assert_eq!(&render(&menu), expected);

	fs::remove_file("only/ru-KZ/menu.ftl").unwrap();
	fs::create_dir_all("only/ru").unwrap();
	fs::copy("delivery/ru/menu.ftl", "only/ru/menu.ftl").unwrap();
	assert!(Menu::from_manifest(Locale::Ru, &manifest).is_ok());
	let error = Menu::from_manifest(locale, &manifest)
		.unwrap_err()
		.to_string();
	assert!(
		error.contains("ru-KZ") && error.contains("menu.ftl"),
		"{error}"
	);
	assert!(Translations::from_manifest(locale, &manifest).is_err());
}

fn term_cases(root: &Path) {
	// This regional locale exists solely in TOML when the executable is built.
	terms::embed_manifest! { const SELECTED = Menu; }
	let embedded = SELECTED;
	assert_eq!(terms::MODULES.len(), 6);
	assert!(terms::MODULES.windows(2).all(|pair| pair[0] < pair[1]));
	assert!(embedded.read("ru-KZ", "other.ftl").is_err());
	check_index(&embedded, root.join("original"));
	let region = terms::Locale::default();

	assert_eq!(region, terms::Locale::RuKz);
	assert_eq!(terms::Locale::SOURCE, terms::Locale::En);
	assert_eq!(terms::Locale::SOURCE.as_ref(), terms::SOURCE_LANGUAGE);
	assert_eq!(embedded.config().default_language, region.as_ref());

	let menu = terms::Menu::from_manifest(region, &embedded).unwrap();
	assert_eq!(visible(menu.msg_title().to_string()), "Welcome to Орбита!");
	assert_eq!(
		visible(menu.msg_caption().to_string()),
		"Welcome to Орбита!"
	);
	assert_eq!(visible(menu.msg_quantity(21).to_string()), "21 item");
	let english = terms::Menu::from_manifest(terms::Locale::En, &embedded).unwrap();
	assert_eq!(visible(english.msg_quantity(21).to_string()), "21 items");

	for (case, locale, welcome) in [
		("original", "ru", "Запустить Orbit Плюс"),
		("both", "ru", "Запустить Orbit Plus"),
		("unused", "ru", "Играть"),
		("filtered", "ru", "Запустить Орбит Плюс"),
		("filtered", "ru-KZ", "Запустить Orbit Плюс"),
		("explicit", "ru-KZ", "Запустить Орбит"),
		("no-weapon", "ru-KZ", "Запустить Orbit Плюс"),
		("via-hint", "ru-KZ", "Запустить Orbit Плюс"),
	] {
		let source = fs::read_to_string(root.join(case).join(locale).join("menu.ftl")).unwrap();
		terms::Menu::validate(source.as_bytes()).unwrap();
		let menu = terms::Menu::new(locale.parse().unwrap(), source.as_bytes()).unwrap();
		assert_eq!(visible(menu.msg_welcome().to_string()), welcome);

		let pickup = match case {
			"no-weapon" | "via-hint" => "Подобрать предмет",
			_ => "Поднять секиру",
		};
		assert_eq!(visible(menu.msg_pickup().to_string()), pickup);
		assert_eq!(menu.msg_quit(), "Выход");

		match case {
			"unused" => {
				assert!(!source.contains("-brand ="));
				assert!(source.contains("-edition = Плюс"));
			}
			"no-weapon" => assert!(!source.contains("-weapon")),
			"via-hint" => {
				assert!(source.contains("-hint ="));
				assert!(source.contains("-weapon = секиру"));
			}
			_ => {}
		}
	}
}
