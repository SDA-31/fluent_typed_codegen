//! Check build-script tracking through a real, isolated Cargo consumer.
use super::Fixture;
use std::{fs, path::PathBuf, process::Command};

#[test]
fn cargo_tracks_original_modules_and_recovers_after_removal() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();

	for language in ["de", "fr", "pt-BR"] {
		fixture.write(
			&format!("data/strings/languages/{language}/extra.ftl"),
			"title = Extra module\n",
		);
	}

	let generator = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
	let generator = generator.to_str().unwrap().replace('\\', "/");
	fixture.write(
		"Cargo.toml",
		&format!(
			r#"[package]
name = "codegen-incremental-probe"
version = "0.0.0"
edition = "2024"
exclude = ["data/**"]
[package.metadata.localization]
manifest = "data/strings/localization.toml"
[workspace]
[build-dependencies]
fluent_typed_codegen = {{ path = {generator:?} }}
"#
		),
	);
	fixture.write(
		"build.rs",
		"fn main() -> std::process::ExitCode { fluent_typed_codegen::build() }\n",
	);
	fixture.write(
		"src/lib.rs",
		"include!(concat!(env!(\"OUT_DIR\"), \"/locale_modules.rs\"));\n",
	);
	let output = check(&fixture, true).expect("consumer build script ran");
	let inventory = crate::discovery::discover(&fixture.0, &settings, &Default::default()).unwrap();
	let mut directives = Vec::new();
	super::super::pipeline::track_inputs(&inventory, &mut directives).unwrap();
	let directives = String::from_utf8(directives).unwrap();

	// Directory scanning alone can miss deletion when directory timestamps lag.
	// Every original input must be tracked, not just upstream's staged copies.
	for language in ["de", "fr", "pt-BR"] {
		for module in ["ui/main.ftl", "extra.ftl"] {
			let path = fixture
				.0
				.join(format!("data/strings/languages/{language}/{module}"));
			let directive = format!("cargo::rerun-if-changed={}", path.display());
			assert!(
				directives.lines().any(|line| line == directive),
				"{directive}"
			);
		}
	}

	let missing = fixture.0.join("data/strings/languages/fr/extra.ftl");
	fs::remove_file(&missing).unwrap();
	check(&fixture, false);
	fixture.write("data/strings/languages/fr/extra.ftl", "title = Restored\n");
	check(&fixture, true);

	for language in ["de", "fr", "pt-BR"] {
		fs::remove_file(
			fixture
				.0
				.join(format!("data/strings/languages/{language}/extra.ftl")),
		)
		.unwrap();
	}

	check(&fixture, true);
	let metadata = output.join("locale_modules.rs");
	assert!(!fs::read_to_string(&metadata).unwrap().contains("extra.ftl"));
	fixture.write(
		"data/strings/languages/es/ui/main.ftl",
		"greeting = Hola { $name }\n",
	);
	check(&fixture, true);
	assert!(fs::read_to_string(&metadata).unwrap().contains("\"es\""));
	fs::remove_file(fixture.0.join("data/strings/languages/es/ui/main.ftl")).unwrap();
	fs::remove_dir(fixture.0.join("data/strings/languages/es/ui")).unwrap();
	fs::remove_dir(fixture.0.join("data/strings/languages/es")).unwrap();
	check(&fixture, true);
	assert!(!fs::read_to_string(&metadata).unwrap().contains("\"es\""));

	// Upstream may need one settling rebuild after writing its staged inputs.
	// Thereafter unchanged builds must not run generation again.
	check(&fixture, true);
	let modified = fs::metadata(&metadata).unwrap().modified().unwrap();

	for _ in 0..2 {
		check(&fixture, true);
		assert_eq!(
			fs::metadata(&metadata).unwrap().modified().unwrap(),
			modified
		);
	}

	// Reuse the compiled build dependency for a real multi-error build script.
	for language in ["fr", "de", "pt-BR"] {
		fs::remove_file(
			fixture
				.0
				.join(format!("data/strings/languages/{language}/ui/main.ftl")),
		)
		.unwrap();
		fs::remove_dir(
			fixture
				.0
				.join(format!("data/strings/languages/{language}/ui")),
		)
		.unwrap();
		fs::remove_dir(fixture.0.join(format!("data/strings/languages/{language}"))).unwrap();
	}

	fixture.regional();
	fixture.write(
		"data/strings/languages/ru/menu.ftl",
		"play = Играть\nquit = Выход\nwelcome = Привет, { $who }!\nharvest = Урожай\n",
	);
	let log = invoke(&fixture);
	let stderr = String::from_utf8_lossy(&log.stderr);
	assert!(!log.status.success(), "{stderr}");
	assert!(stderr.contains("incompatible play.tooltip"), "{stderr}");
	assert!(stderr.contains("expected $name, found $who"), "{stderr}");
	assert_eq!(stderr.matches("affected: ru, ru-KZ").count(), 1, "{stderr}");
	assert_eq!(
		stderr
			.lines()
			.filter(|line| line.trim() == "affected: ru")
			.count(),
		1,
		"{stderr}"
	);
}

fn check(fixture: &Fixture, success: bool) -> Option<PathBuf> {
	let output = invoke(fixture);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert_eq!(output.status.success(), success, "{stderr}");

	if !success {
		assert!(stderr.contains("extra.ftl"), "{stderr}");
	}
	output.stdout.split(|byte| *byte == b'\n').find_map(|line| {
		let event: serde_json::Value = serde_json::from_slice(line).ok()?;

		if event["reason"] != "build-script-executed"
			|| !event["package_id"]
				.as_str()?
				.contains("codegen-incremental-probe")
		{
			return None;
		}

		Some(PathBuf::from(event["out_dir"].as_str()?))
	})
}

fn invoke(fixture: &Fixture) -> std::process::Output {
	// Do not share the outer Cargo target directory: its build holds a lock.
	// Dependencies have already been fetched by the enclosing library build.
	Command::new(env!("CARGO"))
		.current_dir(&fixture.0)
		.args([
			"check",
			"--offline",
			"--message-format=json-render-diagnostics",
			"--target-dir",
		])
		.arg(fixture.0.join("target"))
		.output()
		.unwrap()
}

#[path = "regeneration.rs"]
mod regeneration;

#[test]
fn invalid_destinations_are_rejected_before_any_final_file() {
	let fixture = Fixture::new();
	let settings = fixture.regional();
	let output = fixture.0.join("out");
	assert!(crate::build_io::output_path(&output, "../outside").is_err());
	for target in ["modules/menu/translations.rs", ".fluent-typed-codegen.json"] {
		let out = output.join(target.replace('/', "-"));
		fs::create_dir_all(out.join(target)).unwrap();
		assert!(crate::generate(&fixture.0, &out, &settings).is_err());
		assert!(!out.join("prepared/en/menu.ftl").exists());
	}
	#[cfg(unix)]
	{
		let out = output.join("links");
		fs::create_dir_all(&out).unwrap();
		std::os::unix::fs::symlink(&fixture.0, out.join("modules")).unwrap();
		assert!(crate::generate(&fixture.0, &out, &settings).is_err());
		assert!(!out.join("prepared/en/menu.ftl").exists());
		assert!(!fixture.0.join("menu").exists());
	}
}
