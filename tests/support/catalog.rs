//! Run a report on a temporary catalog, checking the process status separately from the text.
use std::fs;
use std::process::Command;
use tempfile::TempDir;

pub struct Catalog(TempDir);

impl Catalog {
	pub fn new(declarations: &str) -> Self {
		let root = tempfile::tempdir().unwrap();
		let config = format!(
			"source-language = 'en'\ndefault-language = 'en'\ntranslations-directory = 'ftl'\n{declarations}"
		);
		fs::write(root.path().join("localization.toml"), config).unwrap();
		Self(root)
	}

	pub fn write(&self, relative: &str, text: &str) {
		let path = self.0.path().join("ftl").join(relative);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}

	pub fn report(&self, view: &str, args: &[&str], status: i32) -> String {
		let output = Command::new(env!("CARGO_BIN_EXE_cargo-fluent-codegen"))
			.current_dir(self.0.path())
			.args([view, "--catalog", "localization.toml"])
			.args(args)
			.output()
			.unwrap();
		assert_eq!(
			output.status.code(),
			Some(status),
			"{view} {args:?}: {output:?}"
		);
		String::from_utf8(output.stdout).unwrap().replace('\\', "/")
	}
}
