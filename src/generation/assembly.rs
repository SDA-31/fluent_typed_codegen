//! Preserve the selected declarations, including comments, without serializing patterns.
use super::{entries::Document, outcome::Decision};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn original(doc: &Document) -> String {
	doc.order
		.iter()
		.map(|name| format!("{}\n", doc.definitions[name].text))
		.collect()
}

pub(super) fn assemble(
	docs: &BTreeMap<String, Document>,
	selected: &BTreeMap<String, Decision>,
	target: &str,
	order: &[String],
) -> String {
	let mut used: BTreeSet<_> = selected.values().map(|d| d.source.as_str()).collect();
	used.insert(target);
	let mut result = String::new();
	for language in used {
		if let Some(doc) = docs.get(language) {
			for notice in &doc.notices {
				result.push_str(notice);
				result.push_str("\n\n");
			}
		}
	}

	let mut seen = BTreeSet::new();
	for key in order.iter().chain(selected.keys()) {
		if !seen.insert(key) {
			continue;
		}
		let Some(row) = selected.get(key) else {
			continue;
		};
		let Some(doc) = docs.get(&row.source) else {
			continue;
		};
		result.push_str(&doc.definitions[key].text);
		result.push('\n');
	}
	result
}
