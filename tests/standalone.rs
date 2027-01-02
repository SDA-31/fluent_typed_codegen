//! The translator only has the executable, the TOML and their sources.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn snapshot(directory: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
	let mut files = BTreeMap::new();

	for entry in fs::read_dir(directory).unwrap() {
		let path = entry.unwrap().path();

		if path.is_dir() {
			files.extend(snapshot(&path));
		} else {
			files.insert(path.clone(), fs::read(path).unwrap());
		}
	}

	files
}

fn run(root: &Path, args: &[&str]) -> Output {
	let before = snapshot(root);
	let output = Command::new(env!("CARGO_BIN_EXE_cargo-fluent-codegen"))
		.current_dir(root)
		.env("OUT_DIR", root.join("out"))
		.env("PATH", "")
		.env_remove("CARGO")
		.args(["check", "--catalog", "localization.toml"])
		.args(args)
		.output()
		.unwrap();
	assert_eq!(snapshot(root), before);
	let stdout = String::from_utf8_lossy(&output.stdout);
	assert!(stdout.contains(env!("CARGO_PKG_VERSION")), "{stdout}");
	assert!(!stdout.contains("cargo::"), "{stdout}");
	output
}

#[test]
fn directory_diagnostics_explain_how_to_fix_the_catalog() {
	let directory = tempfile::tempdir().unwrap();
	let root = directory.path();
	let catalog = root.join("localization.toml");

	fs::create_dir(root.join("en")).unwrap();
	fs::write(root.join("en/menu.ftl"), "play = Play\n").unwrap();
	fs::write(&catalog, "source-language = 'en'\n").unwrap();

	let output = run(root, &[]);
	let error = String::from_utf8_lossy(&output.stderr);

	assert!(!output.status.success());
	assert!(error.contains("translations-directory = \".\""), "{error}");

	fs::write(
		&catalog,
		"languages-directory = '.'\nsource-language = 'en'\n",
	)
	.unwrap();
	let output = run(root, &[]);
	let error = String::from_utf8_lossy(&output.stderr);

	assert!(!output.status.success());
	assert!(
		error.contains("rename `languages-directory` to `translations-directory`"),
		"{error}"
	);

	fs::write(
		&catalog,
		"translations-directory = '.'\nsource-language = 'en'\n",
	)
	.unwrap();
	assert!(run(root, &[]).status.success());
}

#[test]
fn direct_checks_need_no_cargo_and_never_replace_sources_or_a_previous_delivery() {
	let directory = tempfile::tempdir().unwrap();
	let root = directory.path();

	for subdir in ["ftl/en", "ftl/ru", "delivery/ru-KZ", "out"] {
		fs::create_dir_all(root.join(subdir)).unwrap();
	}

	fs::write(root.join("Cargo.toml"), "[invalid").unwrap();
	fs::write(
		root.join("build.rs"),
		"compile_error!(\"build.rs must not run\");",
	)
	.unwrap();
	fs::write(root.join("out/.fluent-typed-codegen.json"), "saved history").unwrap();
	fs::write(root.join("delivery/ru-KZ/menu.ftl"), "play = Previous\n").unwrap();
	fs::write(root.join("localization.toml"),
		"source-language = 'en'\ndefault-language = 'ru-KZ'\ntranslations-directory = 'ftl'\n[locales.ru-KZ]\nparent = 'ru'\n"
	).unwrap();
	fs::write(root.join("ftl/en/menu.ftl"), "play = Play\n").unwrap();
	fs::write(root.join("ftl/ru/menu.ftl"), "play = Играть\n").unwrap();

	let args = ["--locale", "ru-KZ", "--module", "menu.ftl"];
	let output = run(root, &args);
	assert!(output.status.success(), "{output:?}");
	let stdout = String::from_utf8_lossy(&output.stdout);
	assert!(stdout.contains("menu.ftl"), "{stdout}");
	assert!(
		stdout.contains("ru-KZ -> ru") || stdout.contains("ru-KZ → ru"),
		"{stdout}"
	);
	assert!(!String::from_utf8_lossy(&output.stderr).contains("warning"));

	for invalid in [
		&["--module", "menu.ftl"][..],
		&["--locale", "es-MX"],
		&["--workspace"],
		&["--locale", "ru-KZ", "--module", "missing.ftl"],
	] {
		assert!(!run(root, invalid).status.success(), "{invalid:?}");
	}

	fs::write(root.join("ftl/ru/menu.ftl"), "play = {\n").unwrap();
	assert!(!run(root, &args).status.success());
}

/// Close the reader before spawning the CLI so the result is independent of pipe capacity
/// and process scheduling.
fn closed_pipe() -> std::io::PipeWriter {
	let (reader, writer) = std::io::pipe().unwrap();
	drop(reader);
	writer
}

#[test]
fn closing_stdout_preserves_the_operation_and_its_exit_status() {
	let directory = tempfile::tempdir().unwrap();
	let root = directory.path();
	fs::create_dir_all(root.join("ftl/en")).unwrap();
	fs::write(
		root.join("localization.toml"),
		"source-language = 'en'\ndefault-language = 'en'\ntranslations-directory = 'ftl'\n",
	)
	.unwrap();
	let menu = root.join("ftl/en/menu.ftl");
	fs::write(&menu, "play = Play\n").unwrap();

	let run = |args: &[&str], expected| {
		let output = Command::new(env!("CARGO_BIN_EXE_cargo-fluent-codegen"))
			.current_dir(root)
			.args(args)
			.stdout(closed_pipe())
			.output()
			.unwrap();
		let stderr = String::from_utf8_lossy(&output.stderr);
		assert_eq!(output.status.code(), Some(expected), "{args:?}: {stderr}");
		assert!(!stderr.contains("panicked"), "{stderr}");
	};

	run(&["--help"], 0);
	run(&["--version"], 0);
	run(&["origins", "--catalog", "localization.toml"], 0);
	run(
		&[
			"export",
			"--catalog",
			"localization.toml",
			"--destination",
			"delivery",
		],
		0,
	);
	assert_eq!(
		fs::read(root.join("delivery/en/menu.ftl")).unwrap(),
		fs::read(&menu).unwrap()
	);

	fs::write(menu, "play = {\n").unwrap();
	run(&["check", "--catalog", "localization.toml"], 1);
}

#[test]
fn a_closed_diagnostic_pipe_does_not_panic_on_an_invalid_option() {
	let status = Command::new(env!("CARGO_BIN_EXE_cargo-fluent-codegen"))
		.args(["--internal-worker", "--unknown-option"])
		.stderr(closed_pipe())
		.output()
		.unwrap()
		.status;
	assert_eq!(status.code(), Some(1));
}

#[cfg(target_os = "linux")]
#[test]
fn other_stdout_failures_are_reported() {
	let full = fs::File::options().write(true).open("/dev/full").unwrap();
	let output = Command::new(env!("CARGO_BIN_EXE_cargo-fluent-codegen"))
		.arg("--version")
		.stdout(full)
		.output()
		.unwrap();
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert_eq!(output.status.code(), Some(1), "{stderr}");
	assert!(stderr.contains("stdout"), "{stderr}");
}

#[test]
fn only_check_can_allow_untyped_arguments() {
	let directory = tempfile::tempdir().unwrap();
	let root = directory.path();
	fs::create_dir(root.join("en")).unwrap();
	fs::write(
		root.join("localization.toml"),
		"translations-directory='.'\nsource-language='en'\n",
	)
	.unwrap();
	let flag = "--allow-untyped-arguments";
	for (text, strict, relaxed) in [
		("hello = Hi { $name }", false, true),
		(
			"# $name (Strnig) - Typo.\nhello = Hi { $name }",
			false,
			false,
		),
		("# $who (String) - Who.\nhello = Hi { $name }", false, false),
		(
			"# $name (String) - Player.\nhello = Hi { $name }",
			true,
			true,
		),
		(
			"count = { $n ->\n    [one] Single\n   *[other] Many\n    }",
			true,
			true,
		),
	] {
		fs::write(root.join("en/menu.ftl"), format!("{text}\n")).unwrap();
		for (flags, expected) in [(&[][..], strict), (&[flag][..], relaxed)] {
			let result = run(root, flags);
			assert_eq!(
				result.status.success(),
				expected,
				"{text} {flags:?} {result:?}"
			);
		}
	}

	for view in ["export", "tree", "origins", "copies", "summary"] {
		let result = Command::new(env!("CARGO_BIN_EXE_cargo-fluent-codegen"))
			.args([view, flag])
			.output()
			.unwrap();
		assert!(!result.status.success());
		assert!(String::from_utf8_lossy(&result.stderr).contains(flag));
	}
}

#[test]
fn delivery_marks_are_stable_and_invalid_input_never_creates_a_destination() {
	use fluent_typed_codegen::export;

	let dir = tempfile::tempdir().unwrap();
	let root = dir.path();
	let config = "translations-directory = 'ftl'\nsource-language = 'en'\n";
	let manifest = root.join("localization.toml");
	let source = root.join("ftl/en/menu.ftl");
	fs::create_dir_all(source.parent().unwrap()).unwrap();
	fs::write(&manifest, config).unwrap();

	let original = "# Mention @arg $user (Bool)\n# @arg $user — player name\n# $user (String) - A name.\nhello = Hi { $user }\ncaption = { hello }\n";
	fs::write(&source, original).unwrap();
	let first = root.join("first");
	let report = export(&manifest, &first).unwrap();
	assert!(report.is_valid());
	let rendered = report.render("check", None);
	assert!(
		rendered.contains("menu.ftl:2") && rendered.contains("@arg"),
		"{rendered}"
	);
	let delivery = fs::read_to_string(first.join("en/menu.ftl")).unwrap();
	assert_eq!(delivery.matches("# @arg $user (String)").count(), 2);
	assert!(delivery.contains("player name"));
	assert_eq!(fs::read_to_string(&source).unwrap(), original);

	let second = root.join("second");
	fs::write(&source, &delivery).unwrap();
	assert!(export(&manifest, &second).unwrap().is_valid());
	assert_eq!(
		fs::read_to_string(second.join("en/menu.ftl")).unwrap(),
		delivery
	);

	for problem in [
		"# @arg $user (Number)",
		"# @arg $user (Numbr)",
		"# @arg .tooltip $user (String)",
		"# @arg $unknown (String)",
		"# @arg $user (String)\n# @arg $user (String)",
	] {
		fs::write(&source, format!("{problem}\n{original}")).unwrap();
		let destination = root.join("invalid");
		assert!(!run(root, &[]).status.success(), "{problem}");
		assert!(!export(&manifest, &destination).is_ok_and(|report| report.is_valid()));
		assert!(!destination.exists());
	}
}
