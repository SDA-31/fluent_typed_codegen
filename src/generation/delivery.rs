//! Annotate the finished files only after upstream has produced all methods.
use crate::{
	BuildError, Module,
	discovery::CatalogSources,
	schema::arguments::{self, Signatures},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone)]
pub(crate) struct Annotation {
	pub attribute: Option<String>,
	pub name: String,
	pub kind: Option<String>,
	pub line: usize,
	pub range: std::ops::Range<usize>,
}

/// Each selected original is inspected once, including definitions inherited by multiple locales.
pub(crate) type Inputs = BTreeMap<(String, String, String), (std::path::PathBuf, Vec<Annotation>)>;

pub(crate) fn prepare(
	sources: &mut CatalogSources,
	modules: &BTreeMap<String, Module>,
) -> Result<(), BuildError> {
	for module in modules.values() {
		let mut expected = Signatures::new();
		let mut order = BTreeMap::<_, Vec<_>>::new();

		for method in module.methods() {
			for (name, _, kind) in method.arguments() {
				let id = (method.key(), method.attribute(), name);
				expected.insert(id, kind);
				order.entry(method.key()).or_default().push(id);
			}
		}

		for file in sources
			.modules
			.iter_mut()
			.filter(|file| file.path == module.path())
		{
			let mut supplied = BTreeSet::new();

			for mark in arguments::marks(&file.text) {
				if mark.kind.is_some() {
					supplied.insert((mark.key, mark.attribute, mark.name));
				}
			}

			let newline = if file.text.contains("\r\n") {
				"\r\n"
			} else {
				"\n"
			};
			let mut output = String::with_capacity(file.text.len());

			for line in file.text.split_inclusive('\n') {
				if let Some(entries) = arguments::declaration(line).and_then(|key| order.get(key)) {
					for id @ (_, attribute, name) in entries {
						if supplied.contains(id) {
							continue;
						}

						output.push_str("# @arg ");

						if let Some(attribute) = attribute {
							output.push_str(&format!(".{attribute} "));
						}

						let kind = arguments::label(expected[id]);
						output.push_str(&format!("${name} ({kind}){newline}"));
					}
				}

				output.push_str(line);
			}

			file.text = output;
		}

		for ((path, _, key), (source, annotations)) in &sources.annotations {
			if path != module.path() {
				continue;
			}
			let mut seen = BTreeSet::new();

			for item in annotations {
				let mark = arguments::Mark {
					key,
					attribute: item.attribute.as_deref(),
					name: &item.name,
					kind: item.kind.as_deref(),
					line: item.line,
					range: item.range.clone(),
				};
				let duplicate = mark.kind.is_some() && !seen.insert((mark.attribute, mark.name));

				if let Some(problem) = mark.problem(&expected, duplicate) {
					return Err(BuildError::Catalog {
						path: source.clone(),
						message: format!("line {}: {problem}", mark.line),
					});
				}
			}
		}
	}

	Ok(())
}
