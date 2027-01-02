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
	report: impl FnMut(&str, &str, Range<usize>),
) -> Result<Schema, SchemaError> {
	index(source, report, |_, _| {})
}

// fluent-typed 0.11.0 checks nesting before invoking the recursive parser.
// Counting delimiters only selects the protected path; a wide file is legal.
const MAX_NESTING: usize = 100;

pub(super) fn index(
	source: &str,
	mut report: impl FnMut(&str, &str, Range<usize>),
	mut declaration: impl FnMut(&str, Range<usize>),
) -> Result<Schema, SchemaError> {
	if source
		.bytes()
		.filter(|byte| matches!(byte, b'{' | b'('))
		.nth(MAX_NESTING)
		.is_some()
		&& let Err(error) = fluent_typed::validate_ftl(source.as_bytes(), &[])
	{
		return Err(SchemaError::GuardedParse(match error {
			fluent_typed::L10nError::ResourceParse(errors) => errors,
			other => vec![other.to_string()],
		}));
	}

	let resource = parser::parse(source).map_err(|(_, errors)| SchemaError::Parse(errors))?;
	let offset = |name: &str| name.as_ptr().addr() - source.as_ptr().addr();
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
		let (key, start, value, attributes) = match entry {
			ast::Entry::Message(message) => {
				declare(&mut declarations, message.id.name, Kind::Message)?;
				(
					message.id.name.to_owned(),
					offset(message.id.name),
					message.value,
					message.attributes,
				)
			}
			ast::Entry::Term(term) => {
				declare(&mut declarations, term.id.name, Kind::Term)?;
				(
					format!("-{}", term.id.name),
					offset(term.id.name) - 1,
					Some(term.value),
					term.attributes,
				)
			}
			_ => continue,
		};

		declaration(&key, start..start + key.len());

		if let Some(pattern) = value {
			insert(key.clone(), &pattern)?;
		}

		for attribute in attributes {
			let name = attribute.id.name;
			let key = format!("{key}.{name}");
			let start = offset(name);
			declaration(&key, start..start + name.len());
			insert(key, &attribute.value)?;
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

#[cfg(feature = "build")]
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

pub(super) fn message_name(key: &str) -> &str {
	key.split_once('.').map_or(key, |(name, _)| name)
}

/// Validate a complete translation against the source language's public contract.
///
/// # Errors
/// Rejects invalid Fluent, unresolved or cyclic references and changed public
/// values, attributes or references.
#[cfg(all(test, feature = "build"))]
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

/// Only a mismatch needs a diagnostic pass over the incoming source.
pub(super) fn validate_schema(
	source: &str,
	expected: &[(&str, &[&str])],
	messages: &'static [crate::MessageInfo],
) -> Result<(), SchemaError> {
	let candidate = schema(source)?;
	check_candidate(source, &candidate, expected, messages)
}

pub(super) fn check_candidate(
	source: &str,
	candidate: &Schema,
	expected: &[(&str, &[&str])],
	messages: &'static [crate::MessageInfo],
) -> Result<(), SchemaError> {
	let expected: Schema = expected
		.iter()
		.map(|(key, refs)| {
			(
				(*key).to_owned(),
				refs.iter().map(|s| (*s).to_owned()).collect(),
			)
		})
		.collect();
	let result = validate_complete(candidate, &expected);
	let Err(SchemaError::ChangedKeys(keys)) = result else {
		return result;
	};

	let mut changes = BTreeMap::new();

	for key in keys {
		let (name, attribute) = key
			.split_once('.')
			.map_or((key.as_str(), None), |(name, attr)| (name, Some(attr)));
		let info = messages
			.iter()
			.find(|item| item.key == name && item.attribute == attribute && item.has_value());
		let missing = expected
			.get(&key)
			.into_iter()
			.flat_map(public_references)
			.filter(|reference| {
				!candidate
					.get(&key)
					.is_some_and(|refs| refs.contains(*reference))
			})
			.map(|reference| label(reference))
			.collect();
		let missing_key = !candidate.contains_key(&key);
		changes.insert(
			key.clone(),
			crate::SchemaMismatch {
				key,
				info,
				missing,
				unexpected: Vec::new(),
				missing_key,
			},
		);
	}

	#[cfg(test)]
	DIAGNOSTIC_PASSES.with(|count| count.set(count.get() + 1));

	// Parser offsets refer to these exact bytes, including any inherited entries.
	schema_with_references(source, |key, reference, range| {
		let Some(change) = changes.get_mut(key) else {
			return;
		};
		if reference.starts_with("term:")
			|| expected
				.get(key)
				.is_some_and(|refs| refs.contains(reference))
		{
			return;
		}

		let prefix = &source[..range.start];
		let line = prefix.bytes().filter(|&b| b == b'\n').count() + 1;
		let column = prefix.rsplit('\n').next().unwrap().chars().count() + 1;
		change.unexpected.push(crate::UnexpectedReference {
			reference: source[range.clone()].to_owned(),
			range,
			line,
			column,
		});
	})?;
	Err(SchemaError::Mismatches(changes.into_values().collect()))
}

fn label(reference: &str) -> String {
	if let Some(name) = reference.strip_prefix("variable:") {
		return format!("${name}");
	}

	reference.to_owned()
}

#[cfg(test)]
thread_local! {
	pub(super) static DIAGNOSTIC_PASSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
