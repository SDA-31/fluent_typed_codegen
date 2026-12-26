//! Generated contract checks: translations may change words, not their typed API.
use super::{SchemaError, references};
use fluent_syntax::{ast, parser};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// Message/term/attribute keys mapped to their variable, message, term and function references.
///
/// This is a compatibility fingerprint, not a Rust argument-type checker. Typed
/// argument validation is also performed by the application's generated catalog.
pub type Schema = BTreeMap<String, BTreeSet<String>>;

/// Extract keys and references, ignoring translated prose and declaration order.
///
/// # Errors
/// Rejects Fluent syntax errors, duplicate declarations and colliding identifiers.
pub fn schema(source: &str) -> Result<Schema, SchemaError> {
	schema_with_references(source, |_, _, _| {})
}

/// Emit each occurrence before deduplicating the compatibility fingerprint.
/// Ranges are UTF-8 byte offsets into `source`, including the sigil and any
/// attribute, but excluding surrounding braces and call arguments.
pub fn schema_with_references(
	source: &str,
	mut report: impl FnMut(&str, &str, Range<usize>),
) -> Result<Schema, SchemaError> {
	let resource = parser::parse(source).map_err(|(_, errors)| SchemaError::Parse(errors))?;
	let mut result = Schema::new();
	let mut declarations = BTreeMap::new();

	let mut insert = |key: String, pattern: &ast::Pattern<&str>| {
		let mut collector = Collector {
			source,
			key: &key,
			report: &mut report,
			references: BTreeSet::new(),
		};
		collector.pattern(pattern);

		if result.insert(key.clone(), collector.references).is_some() {
			return Err(SchemaError::DuplicateKey(key));
		}

		Ok(())
	};

	for entry in resource.body {
		let (key, value, attributes) = match entry {
			ast::Entry::Message(message) => {
				declare(&mut declarations, message.id.name, Kind::Message)?;
				(
					message.id.name.to_owned(),
					message.value,
					message.attributes,
				)
			}
			ast::Entry::Term(term) => {
				declare(&mut declarations, term.id.name, Kind::Term)?;
				(
					format!("-{}", term.id.name),
					Some(term.value),
					term.attributes,
				)
			}
			_ => continue,
		};

		if let Some(pattern) = value {
			insert(key.clone(), &pattern)?;
		}

		for attribute in attributes {
			insert(format!("{key}.{}", attribute.id.name), &attribute.value)?;
		}
	}

	Ok(result)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
	Message,
	Term,
}

// Bundle identifiers occupy a shared namespace even for declarations without
// a value. Their attribute sets alone cannot reveal duplicate declarations.
fn declare<'a>(
	declarations: &mut BTreeMap<&'a str, Kind>,
	name: &'a str,
	kind: Kind,
) -> Result<(), SchemaError> {
	let Some(previous) = declarations.insert(name, kind) else {
		return Ok(());
	};

	if previous != kind {
		return Err(SchemaError::NameCollision(name.into()));
	}

	Err(SchemaError::DuplicateKey(match kind {
		Kind::Message => name.into(),
		Kind::Term => format!("-{name}"),
	}))
}

struct Collector<'a, F> {
	source: &'a str,
	key: &'a str,
	report: &'a mut F,
	references: BTreeSet<String>,
}

impl<F: FnMut(&str, &str, Range<usize>)> Collector<'_, F> {
	fn pattern(&mut self, pattern: &ast::Pattern<&str>) {
		for element in &pattern.elements {
			let ast::PatternElement::Placeable { expression } = element else {
				continue;
			};

			self.expression(expression);
		}
	}

	fn expression(&mut self, expression: &ast::Expression<&str>) {
		match expression {
			ast::Expression::Inline(inline) => self.inline(inline),
			ast::Expression::Select { selector, variants } => {
				self.inline(selector);

				for variant in variants {
					self.pattern(&variant.value);
				}
			}
		}
	}

	fn inline(&mut self, inline: &ast::InlineExpression<&str>) {
		match inline {
			ast::InlineExpression::VariableReference { id } => {
				self.record(format!("variable:{}", id.name), "$", id.name, None);
			}
			ast::InlineExpression::MessageReference { id, attribute } => {
				let attr = attribute.as_ref().map(|a| a.name);
				self.record(
					format!("message:{}.{}", id.name, attr.unwrap_or_default()),
					"",
					id.name,
					attr,
				);
			}
			ast::InlineExpression::TermReference {
				id,
				attribute,
				arguments,
			} => {
				let attr = attribute.as_ref().map(|a| a.name);
				self.record(
					format!("term:{}.{}", id.name, attr.unwrap_or_default()),
					"-",
					id.name,
					attr,
				);

				if let Some(arguments) = arguments {
					self.arguments(arguments);
				}
			}
			ast::InlineExpression::FunctionReference { id, arguments } => {
				self.record(format!("function:{}", id.name), "", id.name, None);
				self.arguments(arguments);
			}
			ast::InlineExpression::Placeable { expression } => self.expression(expression),
			ast::InlineExpression::StringLiteral { .. }
			| ast::InlineExpression::NumberLiteral { .. } => {}
		}
	}

	fn arguments(&mut self, arguments: &ast::CallArguments<&str>) {
		for argument in &arguments.positional {
			self.inline(argument);
		}

		for argument in &arguments.named {
			self.inline(&argument.value);
		}
	}

	fn record(&mut self, reference: String, sigil: &str, name: &str, attribute: Option<&str>) {
		// The parser borrows each identifier directly from this FTL source.
		let base = self.source.as_ptr().addr();
		let last = attribute.unwrap_or(name);
		let start = name.as_ptr().addr() - base - sigil.len();
		let end = last.as_ptr().addr() - base + last.len();
		(self.report)(self.key, &reference, start..end);
		self.references.insert(reference);
	}
}

/// Check every explicitly supplied public message as a whole. Missing messages
/// and unresolved references are checked after inherited definitions are selected.
pub fn validate_explicit(candidate: &Schema, expected: &Schema) -> Result<(), SchemaError> {
	let declared = candidate
		.keys()
		.filter(|key| !key.starts_with('-'))
		.map(|key| message_name(key))
		.collect::<BTreeSet<_>>();

	compare(candidate, expected, |key| {
		declared.contains(message_name(key))
	})
}

fn message_name(key: &str) -> &str {
	key.split_once('.').map_or(key, |(name, _)| name)
}

/// Validate a complete translation against the source language's public contract.
///
/// # Errors
/// Rejects invalid Fluent, unresolved or cyclic references and changed public
/// values, attributes or references.
#[cfg(test)]
pub fn validate(candidate: &str, expected: &str) -> Result<(), SchemaError> {
	let candidate = schema(candidate)?;
	let expected = schema(expected)?;

	validate_complete(&candidate, &expected)
}

fn validate_complete(candidate: &Schema, expected: &Schema) -> Result<(), SchemaError> {
	references::validate_references(candidate)?;
	compare(candidate, expected, |_| true)
}

// Local terms may change independently. Direct variables (including those
// inside calls), functions and message references remain part of the contract.
// fluent-typed separately checks the ordered Element markers and Rust types.
fn compare(
	candidate: &Schema,
	expected: &Schema,
	required: impl Fn(&str) -> bool,
) -> Result<(), SchemaError> {
	let mut changed = BTreeSet::new();

	for (key, actual) in candidate {
		if key.starts_with('-') {
			continue;
		}

		let Some(original) = expected.get(key) else {
			changed.insert(key);
			continue;
		};

		if !public_references(actual).eq(public_references(original)) {
			changed.insert(key);
		}
	}

	for key in expected.keys() {
		if !key.starts_with('-') && required(key) && !candidate.contains_key(key) {
			changed.insert(key);
		}
	}

	if changed.is_empty() {
		return Ok(());
	}

	Err(SchemaError::ChangedKeys(
		changed.into_iter().cloned().collect(),
	))
}

fn public_references(references: &BTreeSet<String>) -> impl Iterator<Item = &String> {
	references
		.iter()
		.filter(|reference| !reference.starts_with("term:"))
}

/// Check a candidate against a build-prepared key/reference fingerprint.
///
/// This form never needs the source translation's prose at runtime.
///
/// # Errors
/// Rejects invalid modules and changes to the public contract.
// This function is copied into generated runtime code, rather than called by the host.
#[allow(dead_code)]
pub fn validate_schema(candidate: &str, expected: &[(&str, &[&str])]) -> Result<(), SchemaError> {
	let candidate = schema(candidate)?;
	let expected: Schema = expected
		.iter()
		.map(|(key, references)| {
			(
				(*key).to_owned(),
				references
					.iter()
					.map(|reference| (*reference).to_owned())
					.collect(),
			)
		})
		.collect();
	validate_complete(&candidate, &expected)
}
