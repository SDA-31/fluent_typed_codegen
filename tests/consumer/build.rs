use std::{env, path::PathBuf};

fn main() -> Result<(), l10n::BuildError> {
	let options = l10n::CatalogBuildOptions::default().with_output_directory("app/texts");
	l10n::try_build_with_options(options)?;

	let package = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
	let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("external");
	let settings = l10n::Settings {
		manifest: "external/localization.toml".into(),
	};

	l10n::generate(&package, &output, &settings)
}
