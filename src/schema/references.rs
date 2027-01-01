//! Resolve exact message and term targets within a complete module.
use super::{Schema, SchemaError};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// Keep graph failures independent of file locations. The build adapter supplies
/// the original path, while checked byte loading reports a module schema error.
pub(crate) enum ReferenceError {
	Undefined { key: String, target: String },
	Cyclic { key: String },
}

impl From<ReferenceError> for SchemaError {
	fn from(error: ReferenceError) -> Self {
		match error {
			ReferenceError::Undefined { key, target } => Self::UndefinedReference { key, target },
			ReferenceError::Cyclic { key } => Self::CyclicReference { key },
		}
	}
}

/// Walk all values and attributes, including unreachable local terms. An explicit
/// stack keeps translation-controlled chain lengths off the call stack.
pub(crate) fn validate_references(schema: &Schema) -> Result<(), ReferenceError> {
	let mut finished = BTreeSet::new();
	let mut active = BTreeSet::new();
	let mut stack = Vec::new();

	for (key, references) in schema {
		if finished.contains(key) {
			continue;
		}

		active.insert(key);
		stack.push((key, references.iter()));

		while let Some((key, references)) = stack.last_mut() {
			let Some(reference) = references.next() else {
				active.remove(*key);
				finished.insert(*key);
				stack.pop();
				continue;
			};

			let Some(target) = reference_target(reference) else {
				continue;
			};

			let Some((next, references)) = schema.get_key_value(target.as_ref()) else {
				return Err(ReferenceError::Undefined {
					key: (*key).clone(),
					target: target.into_owned(),
				});
			};

			if finished.contains(next) {
				continue;
			}

			if !active.insert(next) {
				return Err(ReferenceError::Cyclic { key: next.clone() });
			}

			stack.push((next, references.iter()));
		}
	}

	Ok(())
}

fn reference_target(reference: &str) -> Option<Cow<'_, str>> {
	if let Some(message) = reference.strip_prefix("message:") {
		return Some(Cow::Borrowed(message.trim_end_matches('.')));
	}

	let term = reference.strip_prefix("term:")?;
	Some(Cow::Owned(format!("-{}", term.trim_end_matches('.'))))
}

/// Collapse a public message only after the exact attribute graph has passed
/// cycle detection. A term's attributes can be used independently.
pub(super) fn affected_key(key: &str) -> &str {
	if key.starts_with('-') {
		key
	} else {
		super::validation::message_name(key)
	}
}

pub(super) fn reverse(schema: &Schema) -> BTreeMap<String, BTreeSet<String>> {
	let mut users = BTreeMap::<String, BTreeSet<String>>::new();

	for (key, references) in schema {
		for reference in references {
			let Some(target) = reference_target(reference) else {
				continue;
			};

			users
				.entry(affected_key(&target).to_owned())
				.or_default()
				.insert(affected_key(key).to_owned());
		}
	}

	users
}
