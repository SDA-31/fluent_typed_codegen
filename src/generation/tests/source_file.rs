use super::{super::pipeline::generate_inner, Fixture, TestExtension, metadata};
use crate::CatalogBuildOptions;
use std::{fs, time::SystemTime};

#[test]
fn source_module_is_relocatable_and_only_rewritten_when_changed() {
	let mut previous = None;

	for fixture in [Fixture::new(), Fixture::new()] {
		fixture.write("Cargo.toml", metadata());
		let settings = fixture.catalogs();
		let output = fixture.0.join("out");
		let path = fixture.0.join("src/l10n.rs");
		let options = CatalogBuildOptions::default()
			.with_output_file_path("ignored.rs")
			.with_output_file_path("src/l10n.rs")
			.with_output_directory("app/texts");
		let build = || {
			generate_inner(
				&fixture.0,
				&output,
				&settings,
				&options,
				Some(&TestExtension),
			)
		};

		build().unwrap();
		assert!(!fixture.0.join("ignored.rs").exists());
		let rust = fs::read_to_string(&path).unwrap();
		assert!(rust.contains("fn msg_greeting"));
		assert!(rust.contains("fn dsc_greeting"));
		assert!(rust.contains("const CUSTOM_ADAPTER"));
		assert!(rust.contains("/app/texts/prepared/de/ui/main.ftl"));
		assert!(!rust.contains("include!("));
		assert!(!rust.contains(fixture.0.to_str().unwrap()));

		if let Some(first) = previous {
			assert!(first == rust, "checkout paths changed the Rust module");
		}

		let file = fs::File::options().write(true).open(&path).unwrap();
		file.set_modified(SystemTime::UNIX_EPOCH).unwrap();
		drop(file);
		let modified = || fs::metadata(&path).unwrap().modified().unwrap();
		let before = modified();
		build().unwrap();
		assert_eq!(modified(), before);

		let checkout = rust.replace("\n", "\r\n");
		fs::write(&path, &checkout).unwrap();
		build().unwrap();
		assert!(fs::read_to_string(&path).unwrap() == checkout);

		let changed = options.clone().with_prefix("text_");
		generate_inner(&fixture.0, &output, &settings, &changed, None).unwrap();
		let updated = fs::read_to_string(&path).unwrap();
		assert!(updated.contains("fn text_greeting"));
		assert!(!updated.contains("const CUSTOM_ADAPTER"));

		fixture.write("data/strings/languages/de/ui/main.ftl", "invalid = {");
		assert!(build().is_err());
		assert!(fs::read_to_string(&path).unwrap() == updated);
		previous = Some(rust);
	}
}

#[test]
fn source_module_never_replaces_handwritten_files_or_catalog_inputs() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	fixture.write("Cargo.toml", metadata());
	fixture.write("src/main.rs", "fn main() {}");
	let output = fixture.0.join("out");

	for path in [
		"",
		"../other.rs",
		"src/../main.rs",
		"src/main.rs",
		"src/l10n.ftl",
		"data/strings/languages/de/ui/generated.rs",
		"out/translations.rs",
	] {
		let options = CatalogBuildOptions::default().with_output_file_path(path);
		assert!(
			generate_inner(&fixture.0, &output, &settings, &options, None).is_err(),
			"{path}"
		);
	}

	assert_eq!(
		fs::read_to_string(fixture.0.join("src/main.rs")).unwrap(),
		"fn main() {}"
	);
	assert!(!output.join("translations.rs").exists());
}

#[cfg(unix)]
#[test]
fn source_module_rejects_symlinks_in_the_destination() {
	let fixture = Fixture::new();
	let outside = Fixture::new();
	let settings = fixture.catalogs();
	let link = fixture.0.join("src");
	std::os::unix::fs::symlink(&outside.0, &link).unwrap();
	let options = CatalogBuildOptions::default().with_output_file_path("src/l10n.rs");
	let error = generate_inner(
		&fixture.0,
		&fixture.0.join("out"),
		&settings,
		&options,
		None,
	)
	.unwrap_err();
	assert!(matches!(error, crate::BuildError::Symlink { path } if path == link));
	assert!(!outside.0.join("l10n.rs").exists());
}

#[test]
fn source_module_checks_ownership_again_before_the_final_rename() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	fixture.write("Cargo.toml", metadata());
	let output = fixture.0.join("out");
	let path = fixture.0.join("src/texts.rs");
	let options = CatalogBuildOptions::default().with_output_file_path("src/texts.rs");

	crate::build_io::BEFORE_REPLACE.with_borrow_mut(|hook| {
		*hook = Some(Box::new(|path| {
			if path.ends_with("src/texts.rs") {
				fs::write(path, "// handwritten")?;
			}

			Ok(())
		}));
	});

	let result = generate_inner(&fixture.0, &output, &settings, &options, None);
	crate::build_io::BEFORE_REPLACE.with_borrow_mut(|hook| *hook = None);

	assert!(
		result
			.unwrap_err()
			.to_string()
			.contains("changed during generation")
	);
	assert_eq!(fs::read_to_string(path).unwrap(), "// handwritten");
}
