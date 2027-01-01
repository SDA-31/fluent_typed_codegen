//! Check direct generation independently of Cargo's decision to run build.rs.
use super::Fixture;
use crate::{Settings, generate};
use std::{
	collections::BTreeMap,
	fs,
	path::{Path, PathBuf},
	time::{Duration, SystemTime},
};

const EN: &str = "data/strings/languages/en/menu.ftl";
const RU: &str = "data/strings/languages/ru/menu.ftl";
const REGION: &str = "data/strings/languages/ru-KZ/menu.ftl";
const OTHER: &str = "data/strings/languages/en/other.ftl";
const FOREIGN: &str = "unrelated.txt";
const ALL: &[&str] = &["en", "ru", "ru-KZ"];

#[test]
fn regional_edits_rewrite_only_changed_outputs_and_match_a_clean_build() {
	let fixture = Fixture::new();
	let settings = fixture.regional();
	fixture.write(OTHER, "# @translate=no\ntitle = Independent\n");
	fixture.write(
		"generated/unrelated.txt",
		"belongs to a different build step",
	);
	let output = fixture.0.join("generated");
	let inputs = snapshot(&fixture.0.join("data"));
	generate(&fixture.0, &output, &settings).unwrap();
	assert_eq!(snapshot(&fixture.0.join("data")), inputs);

	let run = |name, locales: &[&str]| verify(&fixture, &settings, name, locales);
	let source = fs::read_to_string(fixture.0.join(EN)).unwrap();
	let parent = fs::read_to_string(fixture.0.join(RU)).unwrap();
	let regional = fs::read_to_string(fixture.0.join(REGION)).unwrap();
	let prepared = || fs::read_to_string(output.join("prepared/ru-KZ/menu.ftl")).unwrap();
	let api = || fs::read_to_string(output.join("modules/menu/translations.rs")).unwrap();

	assert_eq!(run("repeat", &[]), 0);
	let commented = source.replace("Public product name", "Registered product name");
	fixture.write(EN, &commented);
	run("comment", ALL);
	assert!(prepared().contains("Registered product name"));
	assert!(api().contains("Registered product name"));
	assert!(!api().contains("@translate=no"));

	fixture.write(RU, &format!("{parent}product = Орбита\n"));
	run("excluded-local", &["ru"]);
	assert!(prepared().contains("product = Orbit"));

	let filtered = commented.replace(
		"@translate=no",
		"@localeFilterType=exclude\n# @localeFilterList=de",
	);
	fixture.write(EN, &filtered);
	run("rule", &["ru-KZ"]);
	assert!(prepared().contains("product = Орбита"));
	assert!(!prepared().contains("@localeFilter"));
	assert!(!api().contains("@localeFilter"));

	let equivalent = filtered.replace(
		"@localeFilterType=exclude",
		"@translate=no\n# @localeFilterType=include",
	);
	fixture.write(EN, &equivalent);
	assert_eq!(run("equivalent-rule", &[]), 0);
	assert!(!prepared().contains("@translate"));
	assert!(!api().contains("@translate"));

	let edited = format!("{}product = Орбита\n", parent.replace("Выход", "Выйти"));
	fixture.write(RU, &edited);
	run("shared", &["ru", "ru-KZ"]);
	assert!(prepared().contains("quit = Выйти"));

	fixture.write(REGION, &format!("{regional}quit = Выйти\n"));
	assert_eq!(run("copy", &[]), 0);
	fixture.write(RU, &edited.replace("Выйти", "Закрыть"));
	run("shadowed", &["ru"]);
	assert!(prepared().contains("quit = Выйти"));

	fixture.write(
		REGION,
		&format!("{}quit = Выйти\n", regional.replace("тутовник", "ягода")),
	);
	run("term", &["ru-KZ"]);
	assert!(prepared().contains("-berry = ягода"));

	fs::remove_file(fixture.0.join(OTHER)).unwrap();
	run("remove-module", &[]);
	assert!(!output.join("prepared/ru-KZ/other.ftl").exists());
	fixture.write(OTHER, "# @translate=no\ntitle = Back\n");
	run("restore-module", &[]);
	assert!(output.join("prepared/ru-KZ/other.ftl").exists());

	let config = fs::read_to_string(fixture.0.join(&settings.manifest)).unwrap();
	fs::write(
		fixture.0.join(&settings.manifest),
		format!("{config}\n[locales.ru-UA]\nparent='ru'\n"),
	)
	.unwrap();
	run("add-locale", &["ru-UA"]);
	fs::write(fixture.0.join(&settings.manifest), config).unwrap();
	run("remove-locale", &[]);
	assert!(!output.join("prepared/ru-UA/menu.ftl").exists());
}

#[test]
fn last_reference_controls_required_terms_across_successive_builds() {
	let fixture = Fixture::new();
	let settings = fixture.regional();
	fixture.write(EN, "# @translate=no\n-brand = Orbit { -edition }\n-edition = Plus\nwelcome = Launch { -brand }\npickup = Pick up\nquit = Quit\n");
	fixture.write(RU, "-edition = Плюс\nwelcome = Запустить { -brand }\n-weapon = секиру\npickup = Поднять { -weapon }\nquit = Выход\n");
	fixture.write(REGION, "");
	fixture.write(
		"generated/unrelated.txt",
		"belongs to a different build step",
	);
	let output = fixture.0.join("generated");
	generate(&fixture.0, &output, &settings).unwrap();

	for (name, local, terms) in [
		("remove-brand", "welcome = Играть\n", &["-weapon"][..]),
		("restore-brand", "", &["-brand", "-edition", "-weapon"]),
		(
			"remove-weapon",
			"pickup = Подобрать предмет\n",
			&["-brand", "-edition"],
		),
		("restore-weapon", "", &["-brand", "-edition", "-weapon"]),
		(
			"restore-indirectly",
			"pickup = Подобрать предмет\n-hint = Поднять { -weapon }\n",
			&["-brand", "-edition", "-hint", "-weapon"],
		),
	] {
		fixture.write(REGION, local);
		verify(&fixture, &settings, name, &["ru-KZ"]);
		let module = fs::read_to_string(output.join("prepared/ru-KZ/menu.ftl")).unwrap();
		let mut present = module
			.lines()
			.filter(|line| line.starts_with('-'))
			.map(|line| line.split_once(' ').unwrap().0)
			.collect::<Vec<_>>();
		present.sort();
		assert_eq!(present, terms, "{name}");
	}
}

type Snapshot = BTreeMap<PathBuf, (Vec<u8>, SystemTime)>;

fn snapshot(root: &Path) -> Snapshot {
	let mut todo = vec![root.to_path_buf()];
	let mut result = Snapshot::new();

	while let Some(directory) = todo.pop() {
		for entry in fs::read_dir(directory).unwrap() {
			let entry = entry.unwrap();
			let path = entry.path();
			assert!(
				!entry.file_type().unwrap().is_symlink(),
				"unexpected link: {path:?}"
			);

			if path.is_dir() {
				todo.push(path);
				continue;
			}

			let relative = path.strip_prefix(root).unwrap().to_path_buf();
			let time = fs::metadata(&path).unwrap().modified().unwrap();
			result.insert(relative, (fs::read(path).unwrap(), time));
		}
	}

	result
}

fn verify(fixture: &Fixture, settings: &Settings, step: &str, changed_menus: &[&str]) -> usize {
	let output = fixture.0.join("generated");
	let inputs = snapshot(&fixture.0.join("data"));

	// Backdate before each build so coarse filesystem clocks cannot hide a rewrite.
	let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);

	for file in snapshot(&output).keys() {
		fs::File::options()
			.write(true)
			.open(output.join(file))
			.unwrap()
			.set_modified(old)
			.unwrap();
	}

	let before = snapshot(&output);
	generate(&fixture.0, &output, settings).unwrap();
	let mut after = snapshot(&output);
	assert_eq!(after[Path::new(FOREIGN)], before[Path::new(FOREIGN)]);

	let mut writes = 0;
	let mut menus = Vec::new();

	for (path, (bytes, time)) in &after {
		if let Some((prior, modified)) = before.get(path) {
			assert_eq!(bytes == prior, time == modified, "{step}: {path:?}");

			if time == modified {
				continue;
			}
		}

		writes += 1;

		if path.starts_with("prepared") && path.ends_with("menu.ftl") {
			menus.push(path.iter().nth(1).unwrap().to_str().unwrap());
		}
	}

	eprintln!("{step}: {writes} writes");
	assert_eq!(menus, changed_menus, "{step}");

	// Generate at the identical absolute path so include paths match byte-for-byte.
	// Restore the incremental tree for the next edit, including its previous history.
	let saved = fixture.0.join("saved");
	fs::rename(&output, &saved).unwrap();
	generate(&fixture.0, &output, settings).unwrap();
	let clean = snapshot(&output);
	fs::rename(&output, fixture.0.join(step)).unwrap();
	fs::rename(&saved, &output).unwrap();
	assert_eq!(snapshot(&fixture.0.join("data")), inputs);
	after.remove(Path::new(FOREIGN)).unwrap();
	assert_eq!(
		after.keys().collect::<Vec<_>>(),
		clean.keys().collect::<Vec<_>>(),
		"{step}"
	);

	for (path, (bytes, _)) in clean {
		assert_eq!(after[&path].0, bytes, "{step}: {path:?}");
	}

	writes
}

const HISTORY: &str = ".fluent-typed-codegen.json";

fn service(path: &Path) -> bool {
	path.starts_with("inputs") || path.starts_with("contract-inputs")
}

fn results(root: &Path) -> Snapshot {
	if !root.try_exists().unwrap() {
		return Snapshot::new();
	}

	snapshot(root)
		.into_iter()
		.filter(|(path, _)| !service(path))
		.collect()
}

/// Count only actual replacements in this thread and output directory.
fn fail_after<T>(root: &Path, mut remaining: usize, run: impl FnOnce() -> T) -> T {
	use crate::build_io::BEFORE_REPLACE;

	struct Reset;

	impl Drop for Reset {
		fn drop(&mut self) {
			BEFORE_REPLACE.set(None);
		}
	}

	fs::create_dir_all(root).unwrap();
	let root = root.canonicalize().unwrap();
	let _reset = Reset;

	BEFORE_REPLACE.set(Some(Box::new(move |path| {
		let Ok(relative) = path.strip_prefix(&root) else {
			return Ok(());
		};

		if service(relative) || relative == Path::new(HISTORY) {
			return Ok(());
		}

		if remaining == 0 {
			return Err(std::io::Error::other("injected replacement failure"));
		}

		remaining -= 1;
		Ok(())
	})));

	run()
}

#[test]
fn no_replacement_on_repeat_and_failure_keeps_the_first_file_intact() {
	let fixture = Fixture::new();
	let settings = fixture.regional();
	let output = fixture.0.join("generated");
	let build = || generate(&fixture.0, &output, &settings);
	build().unwrap();
	let original = results(&output);
	assert!(original.contains_key(Path::new(HISTORY)));
	fail_after(&output, 0, build).unwrap();
	fixture.write(
		RU,
		&fs::read_to_string(fixture.0.join(RU))
			.unwrap()
			.replace("Выход", "Выйти"),
	);
	let error = fail_after(&output, 0, build).unwrap_err();
	assert!(
		error.to_string().contains("injected replacement failure"),
		"{error}"
	);
	assert_eq!(results(&output), original);
	build().unwrap();
	assert_ne!(results(&output), original);
}

#[test]
fn last_module_failure_preserves_outputs_before_extension_hooks() {
	use crate::{CatalogBuildOptions, Extension, Scope, generation::pipeline::generate_inner};

	struct Unreachable;
	impl Extension for Unreachable {
		fn filename(&self) -> &str {
			"adapter.rs"
		}

		fn root_items(&self, _: &[Scope]) -> Vec<syn::Item> {
			panic!("an incomplete module reached the extension");
		}
	}

	let fixture = Fixture::new();
	let settings = fixture.regional();
	let output = fixture.0.join("generated");
	fixture.write(OTHER, "# @translate=no\nwelcome = Hello\n");
	generate(&fixture.0, &output, &settings).unwrap();
	let original = results(&output);
	let source = fs::read_to_string(fixture.0.join(EN)).unwrap();
	fixture.write(EN, &source.replace("Orbit", "Eclipse"));
	fixture.write(OTHER, "# @translate=no\n# $count (String)\nlabel = { $count }\n# @translate=no\n# $count (Number)\ntotal = { $count }\n# @translate=no\nwelcome = { label } { total }\n");

	for options in [
		CatalogBuildOptions::default(),
		CatalogBuildOptions::default().allow_untyped_arguments(),
	] {
		let error = generate_inner(&fixture.0, &output, &settings, &options, Some(&Unreachable))
			.unwrap_err();
		let reason = error.to_string();
		assert!(
			reason.contains("other.ftl") && reason.contains("welcome: missing typed accessor"),
			"{reason}"
		);
		assert!(results(&output) == original);
		let empty = fixture.0.join("clean");
		generate_inner(&fixture.0, &empty, &settings, &options, Some(&Unreachable)).unwrap_err();
		assert!(results(&empty).is_empty());
	}
}

#[test]
fn failed_preflight_and_failed_hooks_leave_all_previous_results_alone() {
	struct Reject(bool);
	impl crate::Extension for Reject {
		fn filename(&self) -> &str {
			"screens.rs"
		}

		fn schema_items(
			&self,
			_: &crate::CatalogSchema<'_>,
		) -> Result<Vec<syn::Item>, Box<dyn std::error::Error>> {
			if self.0 {
				return Err("not ready".into());
			}
			Ok(vec![syn::Item::Verbatim(quote::quote!(
				struct Invalid;
			))])
		}
	}

	for existing in [false, true] {
		let f = Fixture::new();
		let settings = f.regional();
		let out = f.0.join("generated");
		if existing {
			generate(&f.0, &out, &settings).unwrap();
		}
		let original = results(&out);
		let text = fs::read_to_string(f.0.join(EN))
			.unwrap()
			.replace("Orbit", "Eclipse");
		f.write(EN, &text);
		for reject in [false, true] {
			assert!(
				crate::generate_with_extension(&f.0, &out, &settings, &Reject(reject)).is_err()
			);
			assert!(results(&out) == original);
		}
		let root = out.join("translations.rs");
		if existing {
			fs::rename(&root, f.0.join("old.rs")).unwrap();
		}
		fs::create_dir_all(&root).unwrap();
		let before = results(&out);
		assert!(generate(&f.0, &out, &settings).is_err());
		assert!(results(&out) == before);
	}
}

#[test]
fn one_retry_recovers_every_current_file_after_one_complete_replacement() {
	let fixture = Fixture::new();
	let settings = fixture.regional();
	let output = fixture.0.join("generated");
	let run = || generate(&fixture.0, &output, &settings);
	run().unwrap();
	let before = results(&output);
	let original = fs::read_to_string(fixture.0.join(EN)).unwrap();
	fixture.write(EN, &original.replace("Orbit", "Eclipse"));
	let failure = fail_after(&output, 1, run).unwrap_err();
	assert!(failure.to_string().contains("injected replacement failure"));
	assert!(
		matches!(failure,crate::BuildError::Io{operation:crate::IoOperation::Write,ref path,..} if path.starts_with(&output))
	);
	let partial = results(&output);
	let changed: Vec<_> = partial
		.keys()
		.filter(|k| partial[*k] != before[*k])
		.collect();
	assert_eq!(changed.len(), 1);
	assert_eq!(partial[Path::new(HISTORY)], before[Path::new(HISTORY)]);
	run().unwrap();
	let recovered = results(&output);
	assert_eq!(partial[changed[0]], recovered[changed[0]]);
	fs::rename(&output, fixture.0.join("recovered")).unwrap();
	run().unwrap();
	for (path, (bytes, _)) in results(&output) {
		if path != Path::new(HISTORY) {
			assert!(bytes == recovered[&path].0, "{path:?}");
		}
	}
}
