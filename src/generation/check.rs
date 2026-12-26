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

/// Check an explicit TOML, optionally restricting validation to a locale and one module.
/// Inspect the returned report with [CatalogReport::is_valid] before using the result.
///
/// # Errors
/// Returns an error for an unreadable inventory, invalid scope or failed validation tool.
pub fn check(
	catalog: &Path,
	locale: Option<&str>,
	module: Option<&str>,
) -> Result<CatalogReport, BuildError> {
	Ok(verified(catalog, locale, module)?.report)
}

pub(super) fn verified(
	catalog: &Path,
	locale: Option<&str>,
	module: Option<&str>,
) -> Result<CatalogSources, BuildError> {
	let mut sources = inspect(catalog, locale, module)?;
	if !sources.report.is_valid() {
		return Ok(sources);
	}
	let scratch = tempfile::tempdir().map_err(|source| {
		BuildError::io(IoOperation::CreateDirectory, &std::env::temp_dir(), source)
	})?;
	let output = build_io::canonicalize(scratch.path())?;
	sources.stage(&output)?;
	let paths = sources.paths();
	let tree = Node::build(&paths)?;
	upstream::generate(&sources, &paths, &output)?;
	message_types::verify_structured(&sources, &output)?;
	let types = message_types::discover(&paths, &output)?;
	message_types::validate(&tree, &types)?;
	Ok(sources)
}
