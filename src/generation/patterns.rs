//! Compare templates without formatting them or following references.
use fluent_syntax::{ast::Entry, parser};

pub(crate) fn equivalent(left: &str, right: &str) -> bool {
	let Some(left) = definition(left) else {
		return false;
	};

	definition(right).is_some_and(|right| left == right)
}

/// The runtime parser drops comments. Only attribute declarations can be
/// reordered. Patterns retain their whitespace, arguments and variant order.
fn definition(source: &str) -> Option<Entry<&str>> {
	let [mut entry]: [_; 1] = parser::parse_runtime(source).ok()?.body.try_into().ok()?;
	let attributes = match &mut entry {
		Entry::Message(message) => &mut message.attributes,
		Entry::Term(term) => &mut term.attributes,
		_ => return None,
	};

	attributes.sort_unstable_by_key(|attribute| attribute.id.name);

	if attributes.windows(2).any(|pair| pair[0].id == pair[1].id) {
		return None;
	}

	Some(entry)
}

#[cfg(test)]
#[path = "tests/patterns.rs"]
mod tests;
