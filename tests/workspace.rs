//! Exercise Cargo's real default package selection with two owners of the same catalog.
use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use tempfile::TempDir;

fn package(root: &Path, name: &str, settings: &str) {
	let package = root.join(name);
	fs::create_dir_all(package.join("src")).unwrap();
	fs::write(package.join("src/lib.rs"), "").unwrap();
	fs::write(
		package.join("build.rs"),
		"compile_error!(\"build.rs must not run\");",
	)
	.unwrap();
	fs::write(
		package.join("Cargo.toml"),
		format!("[package]\nname = '{name}'\nversion = '0.1.0'\nedition = '2024'\n{settings}"),
	)
	.unwrap();
}

fn fixture() -> TempDir {
	let directory = tempfile::tempdir().unwrap();
	let root = directory.path();
	let manifest = "[workspace]\nresolver = '3'\n\
		members = ['client','editor','tools','server']\n\
		default-members = ['client','editor','tools']\n";
	fs::write(root.join("Cargo.toml"), manifest).unwrap();
	let shared = "[package.metadata.localization]\nmanifest = '../shared/localization.toml'\n";
	package(root, "client", shared);
	package(root, "editor", shared);
	package(root, "tools", "");
	package(
		root,
		"server",
		"[package.metadata.localization]\nmanifest = '../other/localization.toml'\n",
	);

	for name in ["shared", "other"] {
		let catalog = root.join(name);
		fs::create_dir_all(catalog.join("ftl/en")).unwrap();
		fs::create_dir_all(catalog.join("ftl/ru")).unwrap();
		let settings = "source-language = 'en'\ndefault-language = 'ru-KZ'\n\
			translations-directory = 'ftl'\n[locales.ru-KZ]\nparent = 'ru'\n";
		fs::write(catalog.join("localization.toml"), settings).unwrap();
		fs::write(catalog.join("ftl/en/menu.ftl"), "play = Play\n").unwrap();
		fs::write(catalog.join("ftl/ru/menu.ftl"), "play = Играть\n").unwrap();
	}

	directory
}

fn run(root: &Path, args: &[&str]) -> Output {
	Command::new(env!("CARGO_BIN_EXE_cargo-fluent-codegen"))
		.current_dir(root)
		.arg("fluent-codegen")
		.args(args)
		.output()
		.unwrap()
}

fn success(root: &Path, args: &[&str]) -> String {
	let output = run(root, args);
	assert!(output.status.success(), "{args:?}: {output:?}");
	String::from_utf8(output.stdout).unwrap()
}

fn failure(root: &Path, args: &[&str]) -> String {
	let output = run(root, args);
	assert!(!output.status.success(), "{args:?}: {output:?}");
	String::from_utf8(output.stderr).unwrap()
}

#[test]
fn current_package_defaults_and_explicit_selections_group_catalogs_by_resolved_path() {
	let directory = fixture();
	let root = directory.path();
	let default = success(root, &["check"]);
	assert!(default.contains("Packages: client, editor"), "{default}");
	assert!(default.contains("Skipped tools"), "{default}");
	assert_eq!(default.matches("Catalog ").count(), 1);

	let member = success(&root.join("client/src"), &["check"]);
	assert!(member.contains("Packages: client"), "{member}");
	assert!(!member.contains("editor"), "{member}");

	let whole = success(root, &["check", "--workspace"]);
	assert!(whole.contains("Packages: server"), "{whole}");
	assert_eq!(whole.matches("Catalog ").count(), 2);
	let chosen = success(root, &["check", "-p", "editor", "--package", "client"]);
	assert!(chosen.contains("Packages: client, editor"), "{chosen}");
	assert!(!chosen.contains("Skipped tools"), "{chosen}");
	assert!(failure(root, &["check", "-p", "tools"]).contains("tools"));
	assert!(failure(root, &["check", "-p", "absent"]).contains("absent"));
	assert!(failure(&root.join("tools"), &["check"]).contains("no localization"));
	assert!(!root.join("Cargo.lock").exists());
}

#[test]
fn project_and_direct_checks_agree_on_the_scope_and_exit_status() {
	let directory = fixture();
	let root = directory.path();
	let files = root.join("shared/ftl");
	fs::create_dir_all(files.join("fr")).unwrap();
	fs::write(files.join("fr/menu.ftl"), "play = {\n").unwrap();
	let selected = ["--locale", "ru-KZ", "--module", "menu.ftl"];

	for input in [
		["--package", "client"],
		["--catalog", "shared/localization.toml"],
	] {
		failure(root, &input);
		let args = [input.as_slice(), &selected].concat();
		let report = success(root, &args);
		assert!(
			report.contains("ru-KZ") && report.contains("menu.ftl"),
			"{report}"
		);
	}

	fs::write(files.join("ru/menu.ftl"), "play = {\n").unwrap();

	for input in [
		["--package", "client"],
		["--catalog", "shared/localization.toml"],
	] {
		failure(root, &[input.as_slice(), &selected].concat());
	}
}

#[test]
fn project_and_direct_export_produce_identical_complete_modules_and_reject_ambiguous_writes() {
	let directory = fixture();
	let root = directory.path();
	let export = ["export", "--destination", "delivery"];
	let destination = root.join("delivery");
	let refusal = failure(
		root,
		&["export", "--workspace", "--destination", "delivery"],
	);
	assert!(refusal.contains("one valid catalog"), "{refusal}");
	assert!(
		refusal.contains("client") && refusal.contains("server"),
		"{refusal}"
	);
	assert!(!destination.exists());

	let translations = root.join("shared/ftl");

	for locale in ["en", "ru"] {
		fs::write(
			translations.join(locale).join("old.ftl"),
			"old = Original\n",
		)
		.unwrap();
	}

	success(root, &export);
	let regional = destination.join("ru-KZ/menu.ftl");
	let old = destination.join("ru-KZ/old.ftl");
	let old_bytes = fs::read(&old).unwrap();
	let bytes = fs::read(&regional).unwrap();
	assert!(String::from_utf8_lossy(&bytes).contains("Играть"));
	fs::write(destination.join("keep.txt"), "preserve").unwrap();
	failure(root, &export);
	assert_eq!(fs::read(&regional).unwrap(), bytes);
	assert_eq!(fs::read(destination.join("keep.txt")).unwrap(), b"preserve");

	fs::create_dir(root.join("direct")).unwrap();
	success(
		root,
		&[
			"export",
			"--catalog",
			"shared/localization.toml",
			"--destination",
			"direct",
		],
	);

	for locale in ["en", "ru", "ru-KZ"] {
		let path = format!("{locale}/menu.ftl");
		assert_eq!(
			fs::read(destination.join(&path)).unwrap(),
			fs::read(root.join("direct").join(&path)).unwrap()
		);
	}

	for locale in ["en", "ru"] {
		fs::remove_file(translations.join(locale).join("old.ftl")).unwrap();
	}

	success(root, &["export", "--destination", "updated"]);
	assert_eq!(fs::read(&old).unwrap(), old_bytes);
	assert_eq!(fs::read_dir(root.join("updated")).unwrap().count(), 3);

	for locale in ["en", "ru", "ru-KZ"] {
		let updated = root.join("updated").join(locale);
		assert_eq!(fs::read_dir(&updated).unwrap().count(), 1);
		assert!(updated.join("menu.ftl").is_file());
	}
}

#[test]
fn bad_package_metadata_is_an_error_only_when_selected_and_blocks_export() {
	let directory = fixture();
	let root = directory.path();

	for settings in [
		"[package.metadata.localization]\nmanifest = 7\n",
		"[package.metadata.localization]\nmanifest = '/absolute.toml'\n",
		"[package.metadata.localization]\nmanifest = 'gone.toml'\n",
		"[package.metadata.localization]\n",
	] {
		package(root, "server", settings);
		success(root, &["check"]);
		assert!(failure(root, &["check", "--workspace"]).contains("server"));
		failure(
			root,
			&["export", "--workspace", "--destination", "delivery"],
		);
		assert!(!root.join("delivery").exists());
	}
}

#[test]
fn removed_key_does_not_hide_other_selected_catalogs() {
	let fixture = fixture();
	let root = fixture.path();
	for extra in ["", "manifest = '../other/localization.toml'"] {
		package(
			root,
			"server",
			&format!(
				"[package.metadata.localization]\ncatalog = '../other/localization.toml'\n{extra}"
			),
		);
		let result = run(root, &["check", "--workspace", "--allow-untyped-arguments"]);
		assert!(!result.status.success());
		let stderr = String::from_utf8_lossy(&result.stderr);
		assert!(
			stderr.contains("server") && stderr.contains("manifest"),
			"{stderr}"
		);
		let stdout = String::from_utf8_lossy(&result.stdout);
		assert_eq!(
			stdout.matches("Packages: client, editor").count(),
			1,
			"{stdout}"
		);
	}
}
