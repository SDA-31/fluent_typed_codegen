//! Index the original definitions after Fluent has validated the document.
use super::rules::{self, Rule};
use crate::{
	BuildError,
	schema::{self, Schema},
};
use std::{
	collections::BTreeMap,
	path::{Path, PathBuf},
};

/// A Fluent declaration is the smallest unit of inheritance. Its attributes travel with it.
pub(crate) struct Definition {
	pub annotations: Vec<super::delivery::Annotation>,
	pub line: usize,
	pub rule_line: Option<usize>,
	pub rule: Rule,
	pub text: String,
}

/// Original locations of references, including repeated occurrences in one pattern.
pub(crate) struct Reference {
	pub target: String,
	pub line: usize,
	pub column: usize,
}

/// The schema owns structured references. Retain the source slices for lossless assembly.
pub(crate) struct Document {
	pub path: PathBuf,
	pub schema: Schema,
	pub definitions: BTreeMap<String, Definition>,
	pub order: Vec<String>,
	pub references: BTreeMap<String, Vec<Reference>>,
	pub notices: Vec<String>,
	pub warnings: Vec<String>,
}

impl Document {
	pub fn parse(
		path: &Path,
		language: &str,
		text: &str,
		original: bool,
	) -> Result<Self, BuildError> {
		let mut references = BTreeMap::<String, Vec<Reference>>::new();
		let mut starts = vec![0];
		starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
		let schema = schema::schema_with_references(text, |key, target, range| {
			let line = starts.partition_point(|&offset| offset <= range.start);
			let column = text[starts[line - 1]..range.start].chars().count() + 1;
			references
				.entry(key.to_owned())
				.or_default()
				.push(Reference {
					target: target.to_owned(),
					line,
					column,
				});
		})
		.map_err(|source| BuildError::Schema {
			path: path.into(),
			locale: language.into(),
			source,
		})?;
		let mut annotations = BTreeMap::<_, Vec<_>>::new();

		if text.contains("@arg") {
			for mark in crate::schema::arguments::marks(text) {
				annotations
					.entry(mark.key)
					.or_default()
					.push(super::delivery::Annotation {
						attribute: mark.attribute.map(str::to_owned),
						name: mark.name.into(),
						kind: mark.kind.map(str::to_owned),
						line: mark.line,
						range: mark.range,
					});
			}
		}

		let mut doc = Self {
			path: path.to_owned(),
			schema,
			references,
			definitions: BTreeMap::new(),
			order: Vec::new(),
			notices: Vec::new(),
			warnings: Vec::new(),
		};

		// All identifiers have already passed the Fluent parser. Top-level definitions
		// start in column one. Continuations (including closing braces) stay verbatim.
		let mut lines = text.split_inclusive('\n').enumerate().peekable();
		let mut comment = String::new();
		let mut first = 0;
		while let Some((index, line)) = lines.next() {
			if line.starts_with('#') {
				if !comment.is_empty() && (line.starts_with("##") || comment.starts_with("##")) {
					doc.free(&comment, first, original)?;
					comment.clear();
				}
				if comment.is_empty() {
					first = index + 1;
				}
				comment.push_str(line);
				continue;
			}

			if !declaration(line) || comment.starts_with("##") {
				doc.free(&comment, first, original)?;
				comment.clear();
				if !declaration(line) {
					continue;
				}
			}

			let id = line
				.split_once('=')
				.expect("validated Fluent declaration")
				.0
				.trim_end()
				.to_owned();
			let (rule, warnings) = if original {
				rules::parse_at(&comment, true, first).map_err(|message| problem(path, message))?
			} else {
				(Rule::default(), Vec::new())
			};
			for warning in warnings {
				doc.warnings
					.push(format!("{}: {id}: {warning}", path.display()));
			}
			let mut body = rule.strip(&comment);
			comment.clear();
			body.push_str(line);
			while let Some((_, tail)) =
				lines.next_if(|(_, tail)| !declaration(tail) && !tail.starts_with('#'))
			{
				body.push_str(tail);
			}
			doc.order.push(id.clone());
			let annotations = annotations.remove(id.as_str()).unwrap_or_default();
			doc.definitions.insert(
				id,
				Definition {
					annotations,
					line: index + 1,
					rule_line: rule.line(),
					text: body.trim_end_matches(['\r', '\n']).to_owned(),
					rule,
				},
			);
		}

		doc.free(&comment, first, original)?;
		Ok(doc)
	}

	fn free(&mut self, comment: &str, first: usize, original: bool) -> Result<(), BuildError> {
		if comment.is_empty() {
			return Ok(());
		}
		if original {
			rules::parse_at(comment, false, first)
				.map_err(|message| problem(&self.path, message))?;
		}
		self.notices
			.push(comment.trim_end_matches(['\r', '\n']).to_owned());
		Ok(())
	}

	pub fn terms<'a>(&'a self, id: &'a str) -> impl Iterator<Item = String> + 'a {
		self.references
			.range(id.to_owned()..)
			.take_while(move |(key, _)| key.starts_with(id))
			.filter(move |(key, _)| key.split('.').next() == Some(id))
			.flat_map(|(_, refs)| refs)
			.filter_map(|r| r.target.strip_prefix("term:"))
			.map(|name| format!("-{}", name.split('.').next().unwrap()))
	}
}

fn declaration(line: &str) -> bool {
	line.as_bytes()
		.first()
		.is_some_and(|c| c.is_ascii_alphabetic() || *c == b'-')
}

fn problem(path: &Path, message: String) -> BuildError {
	BuildError::Catalog {
		path: path.into(),
		message,
	}
}
