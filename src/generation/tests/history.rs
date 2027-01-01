use super::{Files, Parents, STATE, VERSION, fingerprint, previous, update};
use crate::{Extension, Scope, Settings, build_io, generate, generate_with_extension};
use std::{
	collections::BTreeSet,
	fs,
	path::Path,
	time::{Duration, SystemTime},
};
use syn::Item;

#[test]
fn only_known_locales_warn_once_when_their_direct_parent_changes() {
	let temp = tempfile::tempdir().unwrap();
	let output = temp.path();
	let catalog = output.join("catalog.toml");
	let mut parents = Parents::from([("es".into(), None), ("es-419".into(), None)]);
	let files = BTreeSet::from(["prepared/es/menu.ftl".to_owned()]);
	fs::create_dir_all(output.join("prepared/es")).unwrap();
	fs::write(output.join("prepared/es/menu.ftl"), "play = Jugar").unwrap();

	let run = |parents: &Parents| update(output, &catalog, parents, files.clone()).unwrap();

	assert!(run(&parents).is_empty());
	parents.insert("es-MX".into(), None);
	assert!(run(&parents).is_empty());
	parents.insert("es-AR".into(), Some("es".into()));
	assert!(run(&parents).is_empty());

	for (parent, expected) in [
		(Some("es"), "(none) to es"),
		(Some("es-419"), "es to es-419"),
		(None, "es-419 to (none)"),
	] {
		parents.insert("es-MX".into(), parent.map(str::to_owned));
		let warnings = run(&parents);
		assert_eq!(warnings.len(), 1);
		assert!(warnings[0].contains("es-MX") && warnings[0].contains(expected));
		assert!(run(&parents).is_empty());
	}

	fs::remove_file(output.join(STATE)).unwrap();
	parents.insert("es-MX".into(), Some("es".into()));
	assert!(run(&parents).is_empty());
}

#[test]
fn unknown_or_corrupt_history_cannot_claim_files() {
	let temp = tempfile::tempdir().unwrap();
	let output = temp.path();
	let catalog = output.join("catalog.toml");
	let state = output.join(STATE);
	let parents = Parents::from([("en".to_owned(), None)]);
	let local = "prepared/en/keep.ftl";
	let bytes = b"title = Game";
	fs::create_dir_all(output.join("prepared/en")).unwrap();
	fs::write(output.join(local), bytes).unwrap();
	let owned = Files::from([(local.to_owned(), fingerprint(local, bytes))]);

	for path in [
		"../outside.ftl",
		"prepared/en/../../unrelated.ftl",
		"prepared/en/..\\outside.ftl",
		"/absolute.ftl",
		"modules/title/other.rs",
		"inputs/bad/title/en/module.ftl",
		"prepared/unknown/file.ftl",
	] {
		let mut damaged = owned.clone();
		damaged.insert(path.to_owned(), fingerprint(path, bytes));
		fs::write(
			&state,
			serde_json::to_vec(&(VERSION, &catalog, &parents, damaged, None::<(String, u64)>))
				.unwrap(),
		)
		.unwrap();
		assert!(previous(&state, &catalog).unwrap().is_none());
		update(output, &catalog, &parents, BTreeSet::new()).unwrap();
		assert!(output.join(local).is_file());
	}

	fs::write(&state, b"[1,").unwrap();
	assert!(previous(&state, &catalog).unwrap().is_none());
	let other = output.join("different.toml");
	fs::write(
		&state,
		serde_json::to_vec(&(VERSION, other, &parents, owned, None::<(String, u64)>)).unwrap(),
	)
	.unwrap();
	update(output, &catalog, &parents, BTreeSet::new()).unwrap();
	assert_eq!(fs::read(output.join(local)).unwrap(), bytes);
}

#[test]
fn cleanup_leaves_replaced_and_unrelated_files_alone() {
	let temp = tempfile::tempdir().unwrap();
	let output = temp.path();
	let catalog = output.join("catalog.toml");
	let parents = Parents::from([("en".to_owned(), None)]);
	let prepared = "prepared/en/ui/menu.ftl";
	let staged = "inputs/123456789abcdef0/ui/menu/en/module.ftl";
	let rust = "modules/ui/menu/translations.rs";
	let ftl = "modules/ui/menu/translations.ftl";
	let paths = [prepared, staged, rust, ftl];

	for path in paths {
		let path = output.join(path);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, "original").unwrap();
	}

	let files = paths.into_iter().map(str::to_owned).collect();
	update(output, &catalog, &parents, files).unwrap();
	let unrelated = output.join("modules/ui/menu/local.rs");
	fs::write(&unrelated, "keep").unwrap();
	fs::write(output.join(rust), "replaced").unwrap();

	update(output, &catalog, &parents, BTreeSet::new()).unwrap();

	for removed in [prepared, staged, ftl] {
		assert!(!output.join(removed).exists());
	}

	assert_eq!(fs::read_to_string(unrelated).unwrap(), "keep");
	assert_eq!(fs::read_to_string(output.join(rust)).unwrap(), "replaced");
}

#[cfg(unix)]
#[test]
fn stale_outputs_cannot_follow_redirected_directories_or_symlinks() {
	use std::os::unix::fs::symlink;

	let temp = tempfile::tempdir().unwrap();
	let output = temp.path().join("output");
	let catalog = temp.path().join("catalog.toml");
	let parents = Parents::from([("en".to_owned(), None)]);
	let relative = "prepared/en/title.ftl";
	let path = output.join(relative);
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	fs::write(&path, "owned").unwrap();
	update(
		&output,
		&catalog,
		&parents,
		BTreeSet::from([relative.to_owned()]),
	)
	.unwrap();
	let state = fs::read(output.join(STATE)).unwrap();
	let outside = temp.path().join("outside");
	fs::rename(output.join("prepared"), &outside).unwrap();
	symlink(&outside, output.join("prepared")).unwrap();

	assert!(build_io::output_path(&output, relative).is_err());
	assert!(build_io::output_path(&output, "../outside/en/title.ftl").is_err());
	assert!(build_io::output_path(&output, &outside).is_err());
	assert!(update(&output, &catalog, &parents, BTreeSet::new()).is_err());
	assert_eq!(fs::read(output.join(STATE)).unwrap(), state);
	assert_eq!(
		fs::read_to_string(outside.join("en/title.ftl")).unwrap(),
		"owned"
	);

	let link = output.join("translations.rs");
	symlink(outside.join("en/title.ftl"), &link).unwrap();
	assert!(build_io::write(link, "replacement").is_err());
	assert_eq!(
		fs::read_to_string(outside.join("en/title.ftl")).unwrap(),
		"owned"
	);
}

fn catalog(root: &Path) -> Settings {
	let settings = Settings {
		manifest: "catalog.toml".into(),
	};
	fs::write(
		root.join(&settings.manifest),
		"source-language = 'en'\ndefault-language = 'en'\ntranslations-directory = 'ftl'\n",
	)
	.unwrap();

	for language in ["en", "en-GB"] {
		let directory = root.join("ftl").join(language);
		fs::create_dir_all(&directory).unwrap();
		fs::write(directory.join("menu.ftl"), "# Menu action\nplay = Play\n").unwrap();
	}

	settings
}

#[test]
fn failed_extension_does_not_advance_the_parent_map() {
	struct Broken;

	impl Extension for Broken {
		fn filename(&self) -> &str {
			"broken.rs"
		}

		fn root_items(&self, _: &[Scope]) -> Vec<Item> {
			vec![Item::Verbatim(quote::quote!(pub fn broken(value: ) {}))]
		}
	}

	let temp = tempfile::tempdir().unwrap();
	let root = temp.path().canonicalize().unwrap();
	let settings = catalog(&root);
	let output = root.join("output");
	let manifest = root.join(&settings.manifest);
	generate(&root, &output, &settings).unwrap();
	let state = output.join(STATE);
	let first = fs::read(&state).unwrap();
	let config = fs::read_to_string(&manifest).unwrap();
	fs::write(
		&manifest,
		format!("{config}\n[locales.en-GB]\ninheritance = 'root'\n"),
	)
	.unwrap();

	let failure = generate_with_extension(&root, &output, &settings, &Broken).unwrap_err();
	assert!(failure.to_string().contains("broken.rs"));
	assert_eq!(fs::read(&state).unwrap(), first);

	generate(&root, &output, &settings).unwrap();
	let (parents, _) = previous(&state, &manifest).unwrap().unwrap();
	assert_eq!(parents["en-GB"], None);
	assert_ne!(fs::read(state).unwrap(), first);
}

#[test]
fn repeated_generation_preserves_final_bytes_and_comment_edits_reach_rustdoc() {
	let temp = tempfile::tempdir().unwrap();
	let root = temp.path().canonicalize().unwrap();
	let settings = catalog(&root);
	let output = root.join("output");
	generate(&root, &output, &settings).unwrap();
	let (_, files) = previous(&output.join(STATE), &root.join(&settings.manifest))
		.unwrap()
		.unwrap();
	let fixed = SystemTime::UNIX_EPOCH + Duration::from_secs(86400);
	let paths = files
		.keys()
		.map(String::as_str)
		.chain([STATE, "locale_modules.rs", "translations.rs"])
		.map(|path| output.join(path))
		.collect::<Vec<_>>();

	for path in &paths {
		fs::File::options()
			.write(true)
			.open(path)
			.unwrap()
			.set_modified(fixed)
			.unwrap();
	}

	generate(&root, &output, &settings).unwrap();

	for path in &paths {
		assert_eq!(
			fs::metadata(path).unwrap().modified().unwrap(),
			fixed,
			"{path:?}"
		);
	}

	fs::write(
		root.join("ftl/en/menu.ftl"),
		"# Shown in menu\nplay = Play\n",
	)
	.unwrap();
	generate(&root, &output, &settings).unwrap();

	for path in [
		"prepared/en/menu.ftl",
		"modules/menu/translations.ftl",
		"modules/menu/translations.rs",
	] {
		let contents = fs::read_to_string(output.join(path)).unwrap();
		assert!(contents.contains("Shown in menu"), "{path}");
	}

	for path in [
		"prepared/en-GB/menu.ftl",
		"locale_modules.rs",
		"translations.rs",
	] {
		assert_eq!(
			fs::metadata(output.join(path)).unwrap().modified().unwrap(),
			fixed,
			"{path}"
		);
	}
}

#[test]
fn source_contract_probe_keeps_its_cargo_input_and_never_replaces_module_outputs() {
	let temp = tempfile::tempdir().unwrap();
	let root = temp.path().canonicalize().unwrap();
	let settings = catalog(&root);
	let output = root.join("output");
	generate(&root, &output, &settings).unwrap();
	let published = output.join("modules/menu/translations.rs");
	let previous = fs::read(&published).unwrap();
	assert!(!output.join("contract-inputs").exists());

	let source = "# $icon (Element) - Inline icon.\nnotice = Press { $icon }\n";
	let input = output.join("contract-inputs/en/menu.ftl/en/module.ftl");
	let probe = || {
		crate::upstream::source_contract("menu.ftl", "en", source, &output, &Default::default())
			.unwrap()
	};

	let rust = probe();
	assert!(rust.contains("MESSAGE_CONTRACTS") && rust.contains("msg_notice"));
	assert_eq!(fs::read_to_string(&input).unwrap(), source);
	let fixed = SystemTime::UNIX_EPOCH + Duration::from_secs(946_684_800);
	fs::File::options()
		.write(true)
		.open(&input)
		.unwrap()
		.set_modified(fixed)
		.unwrap();
	assert_eq!(rust, probe());
	assert_eq!(fs::metadata(input).unwrap().modified().unwrap(), fixed);
	assert_eq!(fs::read(published).unwrap(), previous);
}

struct Adapter(&'static str);
impl Extension for Adapter {
	fn filename(&self) -> &str {
		self.0
	}
}

#[test]
fn renamed_or_disabled_extensions_need_a_record_of_an_actual_write() {
	let temp = tempfile::tempdir().unwrap();
	let root = temp.path().canonicalize().unwrap();
	let settings = catalog(&root);
	let out = root.join("target");
	let build = |name| generate_with_extension(&root, &out, &settings, &Adapter(name)).unwrap();
	let off = || generate(&root, &out, &settings).unwrap();
	let ui = out.join("ui.rs");
	let screens = out.join("screens.rs");
	build("ui.rs");
	build("ui.rs");
	build("screens.rs");
	assert!(!ui.exists() && screens.exists());
	fs::write(&screens, "edited by hand").unwrap();
	off();
	assert_eq!(fs::read_to_string(&screens).unwrap(), "edited by hand");
	build("ui.rs");
	let original = fs::read(&ui).unwrap();
	off();
	assert!(!ui.exists());
	fs::write(&ui, &original).unwrap();
	build("ui.rs");
	off();
	assert_eq!(fs::read(&ui).unwrap(), original);
	fs::write(&ui, "old").unwrap();
	build("ui.rs");
	build("UI.rs");
	assert!(out.join("UI.rs").is_file());
	off();
	assert!(!out.join("UI.rs").exists());
}

#[test]
fn v1_history_can_prove_module_ownership_but_cannot_claim_a_rust_extension() {
	let temp = tempfile::tempdir().unwrap();
	let root = temp.path().canonicalize().unwrap();
	let settings = catalog(&root);
	let out = root.join("target");
	fs::create_dir_all(out.join("prepared/en")).unwrap();
	let path = "prepared/en/old.ftl";
	fs::write(out.join(path), b"old").unwrap();
	fs::write(out.join("legacy.rs"), b"old").unwrap();
	let parents = Parents::from([("en".into(), None)]);
	let files = Files::from([(path.to_owned(), fingerprint(path, b"old"))]);
	let state = out.join(STATE);
	fs::write(
		&state,
		serde_json::to_vec(&(1, root.join(&settings.manifest), parents, files)).unwrap(),
	)
	.unwrap();
	generate(&root, &out, &settings).unwrap();
	assert!(!out.join(path).exists());
	assert!(out.join("legacy.rs").exists());
	let saved: serde_json::Value = serde_json::from_slice(&fs::read(state).unwrap()).unwrap();
	assert_eq!(saved[0], 2);
}

#[test]
fn identical_foreign_module_and_unknown_extension_survive_cleanup() {
	let temp = tempfile::tempdir().unwrap();
	let root = temp.path().canonicalize().unwrap();
	let settings = catalog(&root);
	let out = root.join("output");
	for lang in ["en", "en-GB"] {
		fs::write(
			root.join(format!("ftl/{lang}/extra.ftl")),
			"extra = Extra\n",
		)
		.unwrap();
	}
	let build = || generate_with_extension(&root, &out, &settings, &Adapter("ui.rs")).unwrap();
	build();
	let state = out.join(STATE);
	let extra = out.join("modules/extra/translations.rs");
	let expected = fs::read(&extra).unwrap();
	fs::remove_file(&state).unwrap();
	build();
	for lang in ["en", "en-GB"] {
		fs::remove_file(root.join(format!("ftl/{lang}/extra.ftl"))).unwrap();
	}
	generate(&root, &out, &settings).unwrap();
	assert!(out.join("ui.rs").exists());
	assert_eq!(fs::read(extra).unwrap(), expected);
}

#[test]
fn the_old_validator_is_untouched_until_an_extension_takes_ownership() {
	for upgrade in [false, true] {
		let temp = tempfile::tempdir().unwrap();
		let root = temp.path().canonicalize().unwrap();
		let settings = catalog(&root);
		let out = root.join("target");
		let path = out.join("validation.rs");
		let run =
			|| generate_with_extension(&root, &out, &settings, &Adapter("validation.rs")).unwrap();

		if upgrade {
			fs::create_dir_all(&out).unwrap();
			fs::write(&path, "previous validator").unwrap();
		}

		generate(&root, &out, &settings).unwrap();

		if upgrade {
			assert_eq!(fs::read_to_string(&path).unwrap(), "previous validator");
		} else {
			assert!(!path.exists());
		}

		run();
		for name in ["translations.rs", "validation.rs"] {
			let source = fs::read_to_string(out.join(name)).unwrap();
			assert!(!source.contains("include!(\"validation.rs\")"));
			assert!(source.contains("__validate_module"));
		}

		generate(&root, &out, &settings).unwrap();
		assert!(!path.exists());
		run();
		fs::write(&path, "manual edit").unwrap();
		generate(&root, &out, &settings).unwrap();
		assert_eq!(fs::read_to_string(path).unwrap(), "manual edit");
	}
}
