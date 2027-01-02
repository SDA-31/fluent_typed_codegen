use super::{super::pipeline::generate_inner, Fixture, metadata};
use crate::{BuildError, CatalogBuildOptions, FtlOutputOptions};
use std::{error::Error, fs, io, time::SystemTime};

#[test]
fn packaging_uses_prepared_bytes_including_inheritance_and_argument_annotations() {
	let fixture = Fixture::new();
	let settings = fixture.regional();
	fixture.write("Cargo.toml", metadata());
	fixture.write(
		"data/strings/languages/en/extra.ftl",
		"# @translate=no\nplay = Extra\n",
	);
	let out = fixture.0.join("out");
	let run = |output| {
		let options = CatalogBuildOptions::default()
			.with_output_directory("app")
			.with_output_file_path("src/l10n.rs")
			.with_ftl_output(FtlOutputOptions::multi_file("unused"))
			.with_ftl_output(output);
		generate_inner(&fixture.0, &out, &settings, &options, None).unwrap();
	};

	let by_language = || run(FtlOutputOptions::multi_file("gen"));
	by_language();
	let mut combined = Vec::new();

	for language in ["en", "ru", "ru-KZ"] {
		let file = fixture.0.join(format!("gen/{language}.ftl"));
		let bytes = fs::read(&file).unwrap();
		let expected = ["extra.ftl", "menu.ftl"]
			.map(|path| fs::read(out.join(format!("app/prepared/{language}/{path}"))).unwrap())
			.concat();
		assert_eq!(bytes, expected);
		assert!(String::from_utf8_lossy(&bytes).contains("# @arg $name (String)"));
		combined.extend(bytes);
	}

	assert!(!fixture.0.join("unused").exists());
	let preserved = fixture.0.join("gen/en.ftl");
	fs::File::options()
		.write(true)
		.open(&preserved)
		.unwrap()
		.set_modified(SystemTime::UNIX_EPOCH)
		.unwrap();
	let modified = || fs::metadata(&preserved).unwrap().modified().unwrap();
	let before = modified();
	by_language();
	assert_eq!(modified(), before);

	run(FtlOutputOptions::single_file("all.ftl"));
	assert_eq!(fs::read(fixture.0.join("all.ftl")).unwrap(), combined);
	run(FtlOutputOptions::single_compressed_file(
		"all.bin",
		|mut bytes| {
			bytes.reverse();
			Ok(bytes)
		},
	));
	combined.reverse();
	assert_eq!(fs::read(fixture.0.join("all.bin")).unwrap(), combined);
}

#[test]
fn compressor_failure_preserves_the_previous_delivery_and_original_cause() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	let target = fixture.0.join("out");
	let options = CatalogBuildOptions::default()
		.with_ftl_output(FtlOutputOptions::single_file("gen/all.ftl"));
	generate_inner(&fixture.0, &target, &settings, &options, None).unwrap();
	let bytes = || fs::read(fixture.0.join("gen/all.ftl")).unwrap();
	let previous = bytes();
	let prepared = || fs::read(target.join("prepared/fr/ui/main.ftl")).unwrap();
	let old = prepared();

	fixture.write(
		"data/strings/languages/fr/ui/main.ftl",
		"greeting = Bonjour { $name }\n",
	);
	let failing = options.with_ftl_output(FtlOutputOptions::single_compressed_file(
		"gen/all.ftl",
		|_| Err(io::Error::other("codec unavailable").into()),
	));
	let error = generate_inner(&fixture.0, &target, &settings, &failing, None).unwrap_err();
	assert!(matches!(error, BuildError::Compression { .. }));
	assert!(error.source().unwrap().is::<io::Error>());
	assert_eq!(prepared(), old);
	assert_eq!(bytes(), previous);
}

#[test]
fn reject_invalid_ftl_destinations_before_writing() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	let out = fixture.0.join("out");
	let root = "data/strings/languages";
	let inputs = fixture.0.join(root).join("de/ui/main.ftl");
	let previous = fs::read(&inputs).unwrap();

	for output in [
		FtlOutputOptions::multi_file(""),
		FtlOutputOptions::multi_file("../outside"),
		FtlOutputOptions::multi_file(root),
		FtlOutputOptions::single_file("data/strings/languages/de/ui/main.ftl"),
		FtlOutputOptions::single_file("out/prepared/de/ui/main.ftl"),
		FtlOutputOptions::single_file(out.join("prepared/de/ui/main.ftl").to_str().unwrap()),
		FtlOutputOptions::single_file("gen/all.ftl/"),
		FtlOutputOptions::single_file(".git/pack.ftl"),
		FtlOutputOptions::single_compressed_file("src/main.rs", Ok),
		FtlOutputOptions::single_compressed_file("Cargo.toml", Ok),
	] {
		let options = CatalogBuildOptions::default().with_ftl_output(output);
		assert!(generate_inner(&fixture.0, &out, &settings, &options, None).is_err());
		assert!(!out.join("translations.rs").exists());
	}

	assert_eq!(fs::read(inputs).unwrap(), previous);
}

#[cfg(unix)]
#[test]
fn symlinked_delivery_cannot_escape_the_package() {
	let fixture = Fixture::new();
	let settings = fixture.catalogs();
	let outside = Fixture::new();
	std::os::unix::fs::symlink(&outside.0, fixture.0.join("gen")).unwrap();
	let options =
		CatalogBuildOptions::default().with_ftl_output(FtlOutputOptions::multi_file("gen"));
	let error = generate_inner(
		&fixture.0,
		&fixture.0.join("out"),
		&settings,
		&options,
		None,
	)
	.unwrap_err();
	assert!(matches!(error, BuildError::Symlink { .. }));
	assert!(!outside.0.join("de.ftl").exists());
}
