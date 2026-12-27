//! One delivery contains just the complete FTL files. Build history stays private.
use super::{check::verified, outcome::CatalogReport};
use crate::{BuildError, build_io};
use std::path::{Path, PathBuf};

/// Write complete FTL files for every locale to a new or empty directory.
///
/// Pass the path to `localization.toml`. The exported tree keeps the locale
/// and module paths, such as `es/presentation/hud.ftl`. Use [`check()`](crate::check)
/// to validate without writing a delivery.
///
/// # Example
///
/// ```no_run
/// use fluent_typed_codegen::export;
/// use std::path::Path;
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let catalog = Path::new("assets/localizations/localization.toml");
///     let report = export(catalog, Path::new("delivery/ftl"))?;
///
///     if !report.is_valid() {
///         eprint!("{}", report.render("check", None));
///         return Err("export skipped".into());
///     }
///
///     Ok(())
/// }
/// ```
///
/// # Errors
///
/// If [`CatalogReport::is_valid`] returns `false`, the destination stays untouched.
/// A nonempty destination, overlap with the input directory or `OUT_DIR`,
/// or an I/O failure can return [`BuildError`]. Discard partial output
/// after a write failure.
pub fn export(catalog: &Path, destination: &Path) -> Result<CatalogReport, BuildError> {
	let sources = verified(catalog, None, None)?;
	if !sources.report.is_valid() {
		return Ok(sources.report);
	}
	let path = resolve_destination(destination)?;
	let reject = |message: &str| BuildError::Catalog {
		path: path.clone(),
		message: message.into(),
	};
	if path.starts_with(&sources.root)
		|| sources.root.starts_with(&path)
		|| std::env::var_os("OUT_DIR")
			.map(PathBuf::from)
			.and_then(|dir| resolve_destination(&dir).ok())
			.is_some_and(|dir| path.starts_with(&dir) || dir.starts_with(&path))
	{
		return Err(reject(
			"export destination overlaps source or build directories",
		));
	}
	if path
		.try_exists()
		.map_err(|e| BuildError::io(crate::IoOperation::Metadata, &path, e))?
		&& build_io::read_dir(&path)?.next().is_some()
	{
		return Err(reject("export requires a new or empty directory"));
	}
	for module in &sources.modules {
		let file = build_io::output_path(&path, Path::new(&module.language).join(&module.path))?;
		build_io::create_dir_all(file.parent().unwrap())?;
		let mut output = std::fs::File::create_new(&file)
			.map_err(|e| BuildError::io(crate::IoOperation::Write, &file, e))?;
		std::io::Write::write_all(&mut output, module.text.as_bytes())
			.map_err(|e| BuildError::io(crate::IoOperation::Write, &file, e))?;
	}
	Ok(sources.report)
}

fn resolve_destination(destination: &Path) -> Result<PathBuf, BuildError> {
	let absolute = std::path::absolute(destination)
		.map_err(|e| BuildError::io(crate::IoOperation::Canonicalize, destination, e))?;
	let mut parent = absolute.as_path();
	let mut rest = Vec::new();
	while !parent
		.try_exists()
		.map_err(|e| BuildError::io(crate::IoOperation::Metadata, parent, e))?
	{
		let Some(name) = parent.file_name() else {
			return Err(BuildError::Catalog {
				path: parent.into(),
				message: "invalid export path".into(),
			});
		};
		rest.push(name);
		parent = parent.parent().unwrap();
	}
	let mut path = build_io::canonicalize(parent)?;
	for name in rest.into_iter().rev() {
		path.push(name);
	}
	Ok(path)
}
