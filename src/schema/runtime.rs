//! One validator for plain and extended catalogs.
use super::{arguments, partial::Issue};
use crate::{MessageInfo, ModuleLoadError, SchemaError};
use std::collections::BTreeSet;

fn conflicts(source: &str, messages: &[MessageInfo]) -> Vec<Issue> {
	if !source.contains("@arg") {
		return Vec::new();
	}

	let expected = messages
		.iter()
		.flat_map(|message| {
			message
				.arguments
				.iter()
				.map(move |arg| ((message.key, message.attribute, arg.name), arg.kind))
		})
		.collect();
	let mut seen = BTreeSet::new();
	let mut issues = Vec::new();

	for mark in arguments::marks(source) {
		let duplicate = mark.kind.is_some() && !seen.insert((mark.key, mark.attribute, mark.name));

		if let Some(problem) = mark.problem(&expected, duplicate) {
			let key = match mark.attribute {
				Some(attr) => format!("{}.{attr}", mark.key),
				None => mark.key.to_owned(),
			};
			issues.push(Issue {
				key,
				range: Some(mark.range),
				cause: ModuleLoadError::Schema(SchemaError::Argument {
					line: mark.line,
					problem,
				}),
			});
		}
	}

	issues
}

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
	if let Some(issue) = conflicts(source, messages).into_iter().next() {
		return Err(issue.cause);
	}

	fluent_typed::validate_ftl(bytes, contracts)
		.map_err(|error| ModuleLoadError::Upstream(Box::new(error)))
}

/// Validate a file for the generated checked view, retaining all local exclusions.
#[doc(hidden)]
pub fn accept_module(
	path: &'static str,
	bytes: &[u8],
	expected: &[(&str, &[&str])],
	messages: &'static [MessageInfo],
	contracts: &[fluent_typed::MessageContract],
) -> Result<crate::PartialReport, ModuleLoadError> {
	let source = std::str::from_utf8(bytes).map_err(ModuleLoadError::Utf8)?;
	super::partial::accept(
		path,
		source,
		expected,
		messages,
		contracts,
		conflicts(source, messages),
	)
}
