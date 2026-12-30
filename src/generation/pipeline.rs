//! Generate accessors and metadata in Cargo OUT_DIR or an explicit output directory.
use crate::{
	BuildError, Extension, build_io, diagnostics,
	discovery::{CatalogSources, discover},
	message_types, metadata, render,
	settings::Settings,
	source,
	tree::Node,
	upstream,
};
use std::{
	env,
	path::{Path, PathBuf},
	process::ExitCode,
};

/// Check translations and generate the Rust API from `build.rs`.
///
/// Enable `build` on the build dependency. Set `package.metadata.localization.catalog`
/// in the application's `Cargo.toml` to the path of `localization.toml`.
///
/// ```no_run
/// fn main() -> std::process::ExitCode {
///     fluent_typed_codegen::build()
/// }
/// ```
///
/// Cargo runs this script when the configuration or translation files change.
/// It writes generated files to `OUT_DIR`. Return the exit code so Cargo stops
/// on failure. Diagnostics go to stderr. Use [`from_cargo`] to handle
/// [`BuildError`] directly or [`generate`] to choose an output directory.
#[must_use = "return this exit code from build.rs main so generation failures stop the build"]
pub fn build() -> ExitCode {
	diagnostics::build_outcome(from_cargo(), &mut std::io::stderr().lock())
}

/// Run [`build`] with an [`Extension`] that generates an additional Rust file.
#[must_use = "return this exit code from build.rs main"]
pub fn build_with(extension: &dyn Extension) -> ExitCode {
	diagnostics::build_outcome(from_cargo_with(extension), &mut std::io::stderr().lock())
}

/// Generate the Rust API in Cargo's `OUT_DIR` and return any [`BuildError`].
///
/// Use this function when your build script needs to handle errors itself.
/// For the standard build script, [`build`] prints diagnostics and returns an exit code.
///
/// ```no_run
/// fn main() -> Result<(), fluent_typed_codegen::BuildError> {
///     fluent_typed_codegen::from_cargo()
/// }
/// ```
///
/// Cargo tracks the package manifest, catalog settings, locale directories
/// and individual FTL files so adding or removing a file also triggers a build.
///
/// # Errors
///
/// Generation can fail if Cargo's environment variables are missing, an input
/// is invalid or a file cannot be read or written. Discard partial output.
pub fn from_cargo() -> Result<(), BuildError> {
	cargo_generation(None)
}

/// Run [`from_cargo`] with an [`Extension`] and return any [`BuildError`].
///
/// # Errors
/// Returns configuration, catalog, extension-name, unsupported extension-syntax
/// or I/O diagnostics. Extension-hook panics propagate to the caller.
pub fn from_cargo_with(extension: &dyn Extension) -> Result<(), BuildError> {
	cargo_generation(Some(extension))
}

fn cargo_generation(extension: Option<&dyn Extension>) -> Result<(), BuildError> {
	let package = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").ok_or(
		BuildError::Environment {
			variable: "CARGO_MANIFEST_DIR",
		},
	)?);
	let output = PathBuf::from(env::var_os("OUT_DIR").ok_or(BuildError::Environment {
		variable: "OUT_DIR",
	})?);
	let settings = read_settings(&package)?;
	generate_inner(&package, &output, &settings, extension)
}

fn read_settings(package: &Path) -> Result<Settings, BuildError> {
	let manifest_path = package.join("Cargo.toml");
	println!("cargo::rerun-if-changed={}", manifest_path.display());
	let manifest = build_io::read_to_string(&manifest_path)?;
	Settings::from_manifest(&manifest).map_err(|source| BuildError::Config {
		path: Some(manifest_path),
		source,
	})
}

/// Generate Rust code and complete translations in a directory you choose.
///
/// Use this function in a custom build tool or test. For a Cargo build
/// script, [`build`] selects both paths automatically.
///
/// - `package` is the directory containing the application's `Cargo.toml`.
/// - `output` is a dedicated directory under `target/`. The generator creates it
///   if necessary. Keep it separate from translation sources.
/// - `settings` contains the catalog path relative to `package`.
///   Read it with [`Settings::from_manifest`].
///
/// # Example
///
/// Run the [example](https://github.com/SDA-31/fluent_typed_codegen/tree/main/examples/generate)
/// from the generator checkout. The first path selects the minimal
/// application. The second tells the tool where to write its files.
///
/// ```sh
/// cargo run --locked --example generate -- examples/minimal target/generated
/// ```
///
/// ```no_run
#[doc = include_str!("../../examples/generate/main.rs")]
/// ```
///
/// # Output
///
/// Open `target/generated/modules/presentation/hud/translations.rs` to find
/// `msg_greeting`. Each module has its own message names.
///
/// | Path under `output` | Contents |
/// | --- | --- |
/// | `translations.rs` | The generated types and accessors for the catalog tree. |
/// | `locale_modules.rs` and `validation.rs` | Module metadata and validation code. |
/// | `modules/` | Rust methods and Fluent bundles for each module. |
/// | `prepared/` | Complete FTL files for each locale and module. |
/// | `inputs/` | Staged inputs used for Cargo change tracking. |
///
/// Unchanged files retain their timestamps. A successful run removes obsolete
/// files it owns and leaves unrelated files and extensions alone. Cargo
/// tracking directives go to stdout even outside a build script.
///
/// # Errors
///
/// Returns [`BuildError`] for invalid settings, inaccessible files, symlinks,
/// invalid locales, conflicting names or incompatible translations. References
/// must stay within one FTL file. A failed run can leave partial output.
/// Only use the files after the call succeeds.
pub fn generate(package: &Path, output: &Path, settings: &Settings) -> Result<(), BuildError> {
	generate_inner(package, output, settings, None)
}

/// Run [`generate`] with an [`Extension`] for a framework integration.
///
/// # Errors
/// Includes all [`generate`] errors, invalid or colliding extension names and
/// unsupported extension syntax. Extension-hook panics propagate to the caller.
pub fn generate_with(
	package: &Path,
	output: &Path,
	settings: &Settings,
	extension: &dyn Extension,
) -> Result<(), BuildError> {
	generate_inner(package, output, settings, Some(extension))
}

/// Track real translator inputs, including directory membership and deleted files.
pub(super) fn track_inputs(
	sources: &CatalogSources,
	output: &mut impl std::io::Write,
) -> std::io::Result<()> {
	writeln!(output, "cargo::rerun-if-changed={}", sources.root.display())?;

	for input in &sources.inputs {
		writeln!(output, "cargo::rerun-if-changed={}", input.display())?;
	}

	Ok(())
}

struct Generation {
	sources: CatalogSources,
	paths: Vec<String>,
	tree: Node,
	config_path: PathBuf,
}

fn prepare(
	package: &Path,
	settings: &Settings,
	extension: Option<&dyn Extension>,
) -> Result<Generation, BuildError> {
	let package = build_io::canonicalize(package)?;
	let sources = discover(&package, settings)?;
	let paths = sources.paths();
	let tree = Node::build(&paths)?;
	render::validate_extension(&tree, extension)?;

	Ok(Generation {
		sources,
		paths,
		tree,
		config_path: settings.catalog_path(&package),
	})
}

fn generate_inner(
	package: &Path,
	output: &Path,
	settings: &Settings,
	extension: Option<&dyn Extension>,
) -> Result<(), BuildError> {
	if let Some(extension) = extension {
		let filename = extension.filename();
		let path = Path::new(filename);

		if path.file_name().and_then(|name| name.to_str()) != Some(filename)
			|| !filename.ends_with(".rs")
			|| filename.contains(['\\', '#', ':'])
			|| matches!(
				filename,
				"translations.rs" | "locale_modules.rs" | "validation.rs"
			) {
			return Err(BuildError::InvalidExtensionFilename {
				filename: filename.into(),
			});
		}
	}

	let Generation {
		mut sources,
		paths,
		tree,
		config_path,
	} = prepare(package, settings, extension)?;

	println!("cargo::rerun-if-changed={}", config_path.display());
	track_inputs(&sources, &mut std::io::stdout().lock())
		.map_err(|source| BuildError::io(crate::IoOperation::Write, &config_path, source))?;

	build_io::create_dir_all(output)?;
	let output = build_io::canonicalize(output)?;

	sources.stage(&output)?;

	build_io::write(
		output.join("locale_modules.rs"),
		source::format(
			metadata::render(settings, &sources, &config_path)?,
			"locale_modules.rs",
		)?,
	)?;
	upstream::generate(&sources, &paths, &output)?;
	message_types::verify_structured(&sources, &output)?;
	let message_types = message_types::discover(&paths, &output)?;
	message_types::validate(&tree, &message_types)?;
	// A single maintained checker serves discovery and generated checked APIs.
	let validation = crate::schema::runtime_source();
	build_io::write(output.join("validation.rs"), validation)?;
	build_io::write(
		output.join("translations.rs"),
		source::format(
			render::render(&tree, &sources, &message_types, None)?,
			"translations.rs",
		)?,
	)?;

	if let Some(extension) = extension {
		build_io::write(
			output.join(extension.filename()),
			source::format(
				render::render(&tree, &sources, &message_types, Some(extension))?,
				extension.filename(),
			)?,
		)?;
	}

	super::history::finish(&output, &sources)
}
