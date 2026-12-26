//! Resolve declarations without materializing a fallback at an intermediate locale.
use super::{
	entries::Document,
	outcome::{CatalogReport, Decision, Origin},
	patterns,
};
use crate::{SchemaError, schema};
use std::{
	collections::{BTreeMap, BTreeSet, VecDeque},
	path::Path,
};

/// The lookup uses only explicit source files. The active language never affects it.
pub(crate) struct Lookup<'a> {
	pub original: &'a str,
	pub path: &'a str,
	pub root: &'a Path,
	pub docs: &'a BTreeMap<String, Document>,
	pub parents: &'a BTreeMap<String, Option<String>>,
}

impl Lookup<'_> {
	fn alternative(&self, locale: &str, key: &str, chain: &mut Vec<String>) -> Option<String> {
		let original = &self.docs[self.original];
		if original
			.definitions
			.get(key)
			.is_some_and(|d| d.rule.excluded(locale))
		{
			chain.push(self.original.to_owned());
			return Some(self.original.to_owned());
		}
		let mut cursor = locale;
		while let Some(parent) = self.parents.get(cursor).and_then(Option::as_deref) {
			chain.push(parent.to_owned());
			if self
				.docs
				.get(parent)
				.is_some_and(|doc| doc.definitions.contains_key(key))
			{
				return Some(parent.to_owned());
			}
			cursor = parent;
		}
		None
	}

	fn decide(&self, locale: &str, key: &str, report: &mut CatalogReport) -> Decision {
		let reference = &self.docs[self.original];
		let base = reference.definitions.get(key);
		let rule = base
			.and_then(|d| d.rule_line)
			.map(|line| format!("{}:{line}", reference.path.display()));
		let excluded = base.is_some_and(|d| d.rule.excluded(locale));
		let local = self
			.docs
			.get(locale)
			.and_then(|doc| doc.definitions.get(key));
		let mut chain = vec![locale.to_owned()];
		let mut copy = None;
		let (source, origin) = if let Some(definition) = local {
			if locale != self.original {
				let alternative = self.alternative(locale, key, &mut Vec::new());
				if let Some(other) = alternative
					&& let Some(candidate) = self.docs[&other].definitions.get(key)
				{
					if patterns::equivalent(&candidate.text, &definition.text) {
						copy = Some(other);
					} else if excluded {
						report.warnings.insert(format!(
							"{}:{}: {key} differs from the excluded original (rule at {})",
							self.docs[locale].path.display(),
							definition.line,
							rule.as_deref().unwrap_or("source")
						));
					}
				}
			}
			(locale.to_owned(), Origin::Local)
		} else if let Some(other) = self.alternative(locale, key, &mut chain) {
			(
				other,
				if excluded {
					Origin::Original
				} else {
					Origin::Inherited
				},
			)
		} else {
			(String::new(), Origin::Missing)
		};

		let place = if source.is_empty() {
			let missing = self.root.join(locale).join(self.path);
			let requirement = base
				.map(|def| format!(" (defined at {}:{})", reference.path.display(), def.line))
				.unwrap_or_default();
			report.error(
				locale,
				format!("{}: missing {key}{requirement}", missing.display()),
			);
			missing.display().to_string()
		} else {
			let doc = &self.docs[&source];
			format!("{}:{}", doc.path.display(), doc.definitions[key].line)
		};
		Decision {
			locale: locale.into(),
			module: self.path.into(),
			key: key.into(),
			source,
			place,
			rule,
			chain,
			origin,
			copy,
		}
	}

	pub fn select(&self, locale: &str, report: &mut CatalogReport) -> String {
		let original = &self.docs[self.original];
		let mut queue: VecDeque<_> = original
			.order
			.iter()
			.filter(|key| !key.starts_with('-'))
			.cloned()
			.collect();
		if let Some(local) = self.docs.get(locale) {
			for key in &local.order {
				if key.starts_with('-') {
					queue.push_back(key.clone());
				} else if !original.definitions.contains_key(key) {
					report.error(
						locale,
						format!(
							"{}:{}: unexpected message {key}",
							local.path.display(),
							local.definitions[key].line
						),
					);
				}
			}
		}

		let mut decisions = BTreeMap::new();
		while let Some(key) = queue.pop_front() {
			if decisions.contains_key(&key) {
				continue;
			}
			let decision = self.decide(locale, &key, report);
			if let Some(doc) = self.docs.get(&decision.source) {
				queue.extend(doc.terms(&key));
			}
			decisions.insert(key, decision);
		}

		let text = super::assembly::assemble(self.docs, &decisions, locale, &original.order);
		self.validate(locale, &text, &mut decisions, report);
		report.rows.extend(decisions.into_values());
		text
	}

	fn validate(
		&self,
		locale: &str,
		text: &str,
		decisions: &mut BTreeMap<String, Decision>,
		report: &mut CatalogReport,
	) {
		let original = &self.docs[self.original];
		let checked = schema::schema(text).and_then(|candidate| {
			schema::validate_explicit(&candidate, &original.schema)?;
			schema::validate_references(&candidate).map_err(Into::into)
		});

		let Err(error) = checked else {
			return;
		};

		let invalid = match error {
			SchemaError::ChangedKeys(keys) => keys,
			SchemaError::UndefinedReference { ref key, .. }
			| SchemaError::CyclicReference { ref key } => {
				let entry = key.split('.').next().unwrap();
				let place = if let Some(row) = decisions.get_mut(entry) {
					row.origin = Origin::Invalid;
					&row.place
				} else {
					self.path
				};

				report.error(locale, format!("{place}: {error}"));
				Vec::new()
			}
			_ => {
				report.error(locale, format!("{}: {error}", self.path));
				Vec::new()
			}
		};

		for key in invalid {
			let Some(row) = decisions.get_mut(key.split('.').next().unwrap()) else {
				continue;
			};
			if row.origin == Origin::Missing {
				continue;
			}
			row.origin = Origin::Invalid;
			let doc = &self.docs[&row.source];
			let expected = original.schema.get(&key);
			let found = doc.schema.get(&key);
			let describe = |refs: Option<&BTreeSet<String>>| match refs {
				None => "absent".into(),
				Some(refs) if refs.is_empty() => "present".into(),
				Some(refs) => refs
					.iter()
					.map(|r| r.replace("variable:", "$"))
					.collect::<Vec<_>>()
					.join(", "),
			};
			let position = doc
				.references
				.get(&key)
				.and_then(|refs| {
					refs.iter()
						.find(|r| !expected.is_some_and(|set| set.contains(&r.target)))
				})
				.map(|reference| {
					format!(
						"{}:{}:{}",
						doc.path.display(),
						reference.line,
						reference.column
					)
				})
				.unwrap_or_else(|| row.place.clone());
			report.error(
				locale,
				format!(
					"{position}: incompatible {key}, expected {}, found {} (defined at {}:{})",
					describe(expected),
					describe(found),
					original.path.display(),
					original.definitions[&row.key].line
				),
			);
		}
	}
}
