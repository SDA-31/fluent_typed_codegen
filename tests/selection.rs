//! A scoped check validates the chosen parent's chain and only the definitions actually used.
use fluent_typed_codegen::{Settings, check, export, generate};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const SETTINGS: &str = "source-language = 'en'\ntranslations-directory = 'ftl'\n[locales.ru-KZ]\n";
const SOURCE: &str = "play = Play\n    .tooltip = Start\nquit = Quit\n";
const TRANSLATION: &str = "play = Играть\n    .tooltip = Начать\nquit = Выйти\n";
const MENU: &str = "ui/menu.ftl";

struct Fixture {
	root: TempDir,
	catalog: PathBuf,
}

impl Fixture {
	fn new() -> Self {
		let root = tempfile::tempdir().unwrap();
		let catalog = root.path().join("localization.toml");
		fs::write(&catalog, SETTINGS).unwrap();
		let fixture = Self { root, catalog };
		fixture.write("en", MENU, SOURCE);
		fixture.write("ru", MENU, TRANSLATION);
		fixture
	}

	fn write(&self, locale: &str, module: &str, text: impl AsRef<[u8]>) {
		let path = self.root.path().join("ftl").join(locale).join(module);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}

	fn check_menu(&self) {
		let report = check(&self.catalog, Some("ru-KZ"), Some(MENU)).unwrap();
		assert!(report.is_valid(), "{}", report.render("check", None));
	}
}

fn failure(catalog: &Path, locale: Option<&str>, module: Option<&str>) -> String {
	match check(catalog, locale, module) {
		Ok(report) => {
			assert!(
				!report.is_valid(),
				"expected a failed check: {locale:?} {module:?}"
			);
			report.render("check", None)
		}
		Err(error) => error.to_string(),
	}
}

#[test]
fn independent_branch_errors_do_not_skip_validation_of_the_selected_chain() {
	let fixture = Fixture::new();
	fixture.write("ru-KZ", MENU, TRANSLATION);
	let destination = fixture.root.path().join("export");

	for broken in [
		"[locales.es-MX]\nparent = 'es-419'\n[locales.es-419]\nparent = 'es-MX'",
		"[locales.es-MX]\nparent = 'es-419'",
	] {
		fs::write(&fixture.catalog, format!("{SETTINGS}{broken}")).unwrap();
		fixture.check_menu();
		assert!(failure(&fixture.catalog, None, None).contains("es-MX"));
		assert!(failure(&fixture.catalog, Some("es-MX"), None).contains("es-MX"));
		assert!(!export(&fixture.catalog, &destination).is_ok_and(|report| report.is_valid()));
		assert!(!destination.exists());
	}

	for broken in [
		"[locales.ru]\nparent = 'ru-KZ'",
		"[locales.ru]\nparent = 'fr'",
		"[broken",
	] {
		fs::write(&fixture.catalog, format!("{SETTINGS}{broken}")).unwrap();
		failure(&fixture.catalog, Some("ru-KZ"), Some(MENU));
	}
}

#[test]
fn inherited_menu_ignores_independent_files_without_changing_the_parent() {
	let fixture = Fixture::new();
	fixture.write("en", "ui/profile.ftl", "name = Name\n");
	fixture.write("ru", "ui/profile.ftl", "name = Имя\n");
	fixture.write("ru-KZ", "ui/profile.ftl", "name = {\n");
	fixture.write("fr", MENU, "broken = {\n");
	fixture.check_menu();
	failure(&fixture.catalog, Some("ru-KZ"), None);
	failure(&fixture.catalog, None, None);
	failure(&fixture.catalog, Some("ru-KZ"), Some("ui/meny.ftl"));
	failure(&fixture.catalog, None, Some(MENU));
	failure(&fixture.catalog, Some("unknown"), None);

	fixture.write("ru-KZ", "ui/profile.ftl", "name = Профиль\n");
	let report = check(&fixture.catalog, Some("ru-KZ"), None).unwrap();
	assert!(report.is_valid(), "{}", report.render("check", None));

	fixture.write("ru", MENU, [0xff]);
	failure(&fixture.catalog, Some("ru-KZ"), Some(MENU));
}

#[test]
fn a_whole_local_button_shields_an_incomplete_parent_but_keeps_its_other_messages() {
	let fixture = Fixture::new();
	fixture.write("ru", MENU, "play = Играть\nquit = Выйти\n");
	fixture.write("ru-KZ", MENU, "play = Игра\n    .tooltip = Начать\n");
	fixture.check_menu();
	failure(&fixture.catalog, None, None);

	fixture.write("ru-KZ", MENU, "quit = Выход\n");
	let error = failure(&fixture.catalog, Some("ru-KZ"), Some(MENU));
	assert!(error.contains("tooltip") && error.contains("ru"), "{error}");

	// A returned translation can be stale after a new required attribute was added.
	fixture.write("ru", MENU, TRANSLATION);
	fixture.write("ru-KZ", MENU, "play = Игра\n");
	let error = failure(&fixture.catalog, None, None);
	assert!(
		error.contains("tooltip") && error.contains("ru-KZ"),
		"{error}"
	);

	let settings = Settings {
		manifest: "localization.toml".into(),
	};
	let root = fixture.root.path();
	let error = generate(root, &root.join("out"), &settings)
		.unwrap_err()
		.to_string();
	assert!(
		error.contains("tooltip") && error.contains("ru-KZ"),
		"{error}"
	);
}

#[test]
fn a_broken_parent_term_only_affects_the_child_when_referenced() {
	let fixture = Fixture::new();
	fixture.write("en", MENU, "play = Play\nquit = Quit\n");
	fixture.write(
		"ru",
		MENU,
		"-weapon = { -missing }\nplay = { -weapon }\nquit = Выйти\n",
	);
	fixture.write("ru-KZ", MENU, "play = Играть\n");
	fixture.check_menu();
	failure(&fixture.catalog, None, None);

	fixture.write("ru-KZ", MENU, "play = { -weapon }\n");
	let error = failure(&fixture.catalog, Some("ru-KZ"), Some(MENU));
	assert!(error.contains("missing"), "{error}");
}

#[test]
fn skipped_accessors_block_only_the_checked_modules() {
	let fixture = Fixture::new();
	let module = "ui/profile.ftl";
	for locale in ["en", "ru"] {
		fixture.write(
			locale,
			module,
			"# $count (String)\nlabel = { $count }\n# $count (Number)\ntotal = { $count }\nwelcome = { label } { total }\n",
		);
	}

	fixture.check_menu();
	for (locale, filter) in [(None, None), (Some("ru-KZ"), Some(module))] {
		let message = failure(&fixture.catalog, locale, filter);
		assert!(
			message.contains(module) && message.contains("welcome: missing typed accessor"),
			"{message}"
		);
	}

	let delivery = fixture.root.path().join("delivery");
	let error = export(&fixture.catalog, &delivery).unwrap_err().to_string();
	assert!(
		error.contains(module) && error.contains("welcome"),
		"{error}"
	);
	assert!(!delivery.exists());
}
