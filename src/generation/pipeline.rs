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

/// Generate catalogs from a Cargo build script with readable failure output.
///
/// Return this value from `main`: validation errors are printed to stderr and
/// produce a failing exit code without a panic/backtrace. Use [`from_cargo`] when
/// the caller needs to handle the error itself. This does not terminate the process.
///
/// ```no_run
/// fn main() -> std::process::ExitCode {
///     fluent_typed_codegen::build()
/// }
/// ```
#[must_use = "return this exit code from build.rs main so generation failures stop the build"]
pub fn build() -> ExitCode {
	diagnostics::build_outcome(from_cargo(), &mut std::io::stderr().lock())
}

/// As [`build`], with an opt-in framework source extension.
#[must_use = "return this exit code from build.rs main"]
pub fn build_with(extension: &dyn Extension) -> ExitCode {
	diagnostics::build_outcome(from_cargo_with(extension), &mut std::io::stderr().lock())
}

/// Generate using the consuming package's Cargo.toml metadata and Cargo OUT_DIR.
///
/// Call from the consumer's `build.rs` using this crate as a build-dependency. Emits
/// Cargo rerun directives for the manifest, configuration, language tree and each
/// original FTL input. Tracking files individually also detects removed modules.
///
/// # Errors
/// Returns a diagnostic if Cargo environment variables are absent, settings or
/// catalogs are invalid, or generation/file access fails. Propagate this failure
/// instead of including possibly incomplete generated output. Prefer [`build`]
/// for the standard build.rs entrypoint, without `expect` or panic output.
///
/// ```no_run
/// # fn main() -> Result<(), fluent_typed_codegen::BuildError> {
/// fluent_typed_codegen::from_cargo()?;
/// # Ok(())
/// # }
/// ```
pub fn from_cargo() -> Result<(), BuildError> {
	cargo_generation(None)
}

/// As [`from_cargo`], also emitting the extension's entrypoint.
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
	let manifest_path = package.join("Cargo.toml");
	println!("cargo::rerun-if-changed={}", manifest_path.display());
	let manifest = build_io::read_to_string(&manifest_path)?;
	let settings = Settings::from_manifest(&manifest).map_err(|source| BuildError::Config {
		path: Some(manifest_path),
		source,
	})?;
	generate_inner(&package, &output, &settings, extension)
}

/// Generate from explicit paths, for custom build frontends and tests.
///
/// `package` locates relative [`Settings`] paths. `output` is created if missing;
/// put it in Cargo `OUT_DIR` or a tool-owned directory under `target/`, never in
/// source resources. Writes the named facade `translations.rs`, metadata in
/// `locale_modules.rs`, the checked loader's `validation.rs`, and upstream APIs/FTL
/// under `modules/<module path>/`. Persistent `inputs/<inventory hash>/` staging
/// files let upstream Cargo rerun dependencies remain valid between builds.
/// Each module has its own key namespace. Enable the `runtime` feature for the
/// matching Fluent re-exports or use your framework's generated facade.
/// Complete FTL files live under `prepared/<locale>/<module path>`. Unchanged
/// outputs retain their timestamps. A successful generation removes obsolete
/// files it still owns and leaves unrelated files and extensions untouched.
/// Cargo rerun directives go to stdout even outside a Cargo build script.
///
/// # Example
///
/// This tool reads the package directory and output directory from its arguments.
/// Use [`Settings::from_manifest`] to read the same catalog path as [`build`].
/// From the generator checkout, run the
/// [example](https://github.com/SDA-31/fluent_typed_codegen/tree/main/examples/generate)
/// with `cargo run --example generate -- examples/minimal target/generated`.
///
/// ```no_run
#[doc = include_str!("../../examples/generate/main.rs")]
/// ```
///
/// # Errors
/// Rejects invalid configuration, absent/noncanonical languages, symlinked catalog
/// entries, module/schema mismatches, duplicate keys within a file, ambiguous Rust
/// module names, unresolved/cyclic local references, invalid typed Fluent or I/O
/// failures. Cross-file Fluent references are not supported. Output is not
/// transactional; discard failed generation results.
pub fn generate(package: &Path, output: &Path, settings: &Settings) -> Result<(), BuildError> {
	generate_inner(package, output, settings, None)
}

/// As [`generate`], with an additional framework entrypoint.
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

	let package = build_io::canonicalize(package)?;
	let mut sources = discover(&package, settings)?;
	let paths = sources.paths();
	let tree = Node::build(&paths)?;
	render::validate_extension(&tree, extension)?;
	let config_path = settings.catalog_path(&package);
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
