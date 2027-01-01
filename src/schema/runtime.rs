//! One validator for plain and extended catalogs.
use crate::{MessageInfo, ModuleLoadError};

/// Check the contracts emitted by the generator, in order of failure.
#[doc(hidden)]
pub fn validate_module(
	bytes: &[u8],
	expected: &[(&str, &[&str])],
	messages: &'static [MessageInfo],
	contracts: &[fluent_typed::MessageContract],
) -> Result<(), ModuleLoadError> {
	let source = std::str::from_utf8(bytes).map_err(ModuleLoadError::Utf8)?;
	super::validation::validate_schema(source, expected, messages)
		.map_err(ModuleLoadError::Schema)?;
	fluent_typed::validate_ftl(bytes, contracts)
		.map_err(|error| ModuleLoadError::Upstream(Box::new(error)))
}
