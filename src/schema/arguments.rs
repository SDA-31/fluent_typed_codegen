//! Typed delivery annotations attached to a message, independent of host tooling.
use crate::ArgumentKind;
use std::{collections::BTreeMap, ops::Range};

pub(crate) struct Mark<'a> {
	pub key: &'a str,
	pub attribute: Option<&'a str>,
	pub name: &'a str,
	pub kind: Option<&'a str>,
	pub line: usize,
	pub range: Range<usize>,
}

/// Run only on syntax-checked FTL. Column-one identifiers start declarations.
/// A blank line or a group/resource comment detaches preceding comments.
pub(crate) fn marks(source: &str) -> Vec<Mark<'_>> {
	let mut marks = Vec::new();
	let mut pending = Vec::new();
	let mut start = 0;

	for (index, line) in source.split_inclusive('\n').enumerate() {
		let offset = start;
		start += line.len();

		if let Some(comment) = line.strip_prefix('#').filter(|s| !s.starts_with('#')) {
			let mut words = comment.split_whitespace();

			if words.next() != Some("@arg") {
				continue;
			}

			let Some(first) = words.next() else {
				continue;
			};
			let attribute = first.strip_prefix('.');
			let variable = if attribute.is_some() {
				words.next()
			} else {
				Some(first)
			};
			let Some(name) = variable
				.and_then(|s| s.strip_prefix('$'))
				.filter(|s| !s.is_empty())
			else {
				continue;
			};
			let kind = words
				.next()
				.and_then(|s| s.strip_prefix('(')?.strip_suffix(')'));
			let range = offset..offset + line.trim_end_matches(['\r', '\n']).len();
			pending.push((attribute, name, kind, index + 1, range));
			continue;
		}

		if let Some(key) = declaration(line) {
			for (attribute, name, kind, line, range) in pending.drain(..) {
				marks.push(Mark {
					key,
					attribute,
					name,
					kind,
					line,
					range,
				});
			}
		}

		pending.clear();
	}

	marks
}

pub(crate) fn declaration(line: &str) -> Option<&str> {
	if !line.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) {
		return None;
	}

	let (name, _) = line.split_once('=')?;
	Some(name.trim_end())
}

pub(crate) fn label(kind: ArgumentKind) -> &'static str {
	match kind {
		ArgumentKind::String => "String",
		ArgumentKind::Number => "Number",
		ArgumentKind::Boolean => "Bool",
		ArgumentKind::Value => "Value",
	}
}

pub(crate) type Signature<'a> = (&'a str, Option<&'a str>, &'a str);
pub(crate) type Signatures<'a> = BTreeMap<Signature<'a>, ArgumentKind>;

impl Mark<'_> {
	pub(crate) fn signature(&self) -> Signature<'_> {
		(self.key, self.attribute, self.name)
	}

	pub(crate) fn problem(&self, expected: &Signatures<'_>, duplicate: bool) -> Option<String> {
		let found = self.kind?;
		let wanted = expected.get(&self.signature()).copied().map(label);

		if !duplicate && wanted == Some(found) {
			return None;
		}

		let attribute = self.attribute.map(|s| format!(".{s}")).unwrap_or_default();
		let reason = if duplicate {
			"duplicate @arg"
		} else {
			"invalid @arg"
		};
		Some(format!(
			"{reason} on {}{attribute} for ${}, expected {}, found {found}",
			self.key,
			self.name,
			wanted.unwrap_or("no such argument")
		))
	}
}
