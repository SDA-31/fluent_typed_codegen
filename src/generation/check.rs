//! Standalone checks use temporary upstream output and never touch delivery files.
use super::outcome::CatalogReport;
use crate::{
	BuildError, IoOperation, build_io,
	discovery::{CatalogSources, inspect},
	message_types,
	tree::Node,
	upstream,
};
use std::path::Path;

/// Validate a whole catalog or a selected locale and module.
///
/// Pass the path to `localization.toml`. Use `None` for both filters to check
/// everything before delivery. A locale filter also checks its dependencies.
/// A module path starts below the language directory, such as `presentation/hud.ftl`.
///
/// # Example
///
/// Find out where the Spanish greeting comes from. Always inspect
/// [`CatalogReport::is_valid`] even when `check` returns `Ok`.
///
/// ```no_run
/// use fluent_typed_codegen::check;
/// use std::path::Path;
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let catalog = Path::new("assets/localizations/localization.toml");
///     let report = check(catalog, Some("es"), Some("presentation/hud.ftl"))?;
///
///     print!("{}", report.render("origins", Some("greeting")));
///     if !report.is_valid() {
///         return Err("invalid translations".into());
///     }
///
///     Ok(())
/// }
/// ```
///
/// # Errors
///
/// Returns [`BuildError`] if the catalog cannot be inspected, the requested
/// scope is invalid or a generation step fails. An invalid report can describe
/// several translation errors at once.
pub fn check(
	catalog: &Path,
	locale: Option<&str>,
	module: Option<&str>,
) -> Result<CatalogReport, BuildError> {
	Ok(validate(catalog, locale, module, &Default::default(), true)?.report)
}

/// Check using the command-line argument policy without running a build script.
///
/// # Errors
/// See [`check`]. The caller must also inspect [`CatalogReport::is_valid`].
#[cfg(feature = "cli")]
#[doc(hidden)]
pub fn cli_check(
	catalog: &Path,
	locale: Option<&str>,
	module: Option<&str>,
	allow_untyped: bool,
	require_methods: bool,
) -> Result<CatalogReport, BuildError> {
	let options = crate::CatalogBuildOptions::default();
	let options = if allow_untyped {
		options.allow_untyped_arguments()
	} else {
		options
	};
	Ok(validate(catalog, locale, module, &options, require_methods)?.report)
}

pub(super) fn verified(
	catalog: &Path,
	locale: Option<&str>,
	module: Option<&str>,
) -> Result<CatalogSources, BuildError> {
	validate(catalog, locale, module, &Default::default(), true)
}

fn validate(
	catalog: &Path,
	locale: Option<&str>,
	module: Option<&str>,
	options: &crate::CatalogBuildOptions,
	require_methods: bool,
) -> Result<CatalogSources, BuildError> {
	let mut sources = inspect(catalog, locale, module, options)?;
	if !sources.report.is_valid() {
		return Ok(sources);
	}
	let scratch = tempfile::tempdir().map_err(|source| {
		BuildError::io(IoOperation::CreateDirectory, &std::env::temp_dir(), source)
	})?;
	let output = build_io::canonicalize(scratch.path())?;
	let paths = sources.paths();
	let tree = Node::build(&paths)?;
	let (modules, _) = upstream::generate(&sources, &paths, &output)?;
	message_types::verify_structured(&sources, &modules, &output)?;
	let types = message_types::discover(&modules)?;
	message_types::validate(&tree, &types)?;
	if require_methods {
		crate::CatalogSchema::prepare(&mut sources, &tree, &modules, &types)?;
	}

	Ok(sources)
}
