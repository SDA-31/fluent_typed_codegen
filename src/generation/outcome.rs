//! Outcomes belong to a single catalog check. Invalid runs have no deliverable.
use std::{
	collections::{BTreeMap, BTreeSet},
	fmt::Write,
};

/// The selected definition or the reason a message has no usable output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
	/// Explicitly declared in this locale.
	Local,
	/// Taken from an ancestor.
	Inherited,
	/// Kept from the source language.
	Original,
	/// No eligible translation.
	Missing,
	/// The selected entry failed validation.
	Invalid,
	/// A prerequisite failed.
	Unchecked,
}

/// One entry in a finished module, with its original definition and decision.
#[derive(Debug)]
pub struct Decision {
	/// Target locale.
	pub locale: String,
	/// Relative FTL path.
	pub module: String,
	/// Original identifier.
	pub key: String,
	/// Selection rule that supplied this entry.
	pub origin: Origin,
	/// Locale defining the selected text.
	pub source: String,
	/// Source location of the selected entry.
	pub place: String,
	/// Source location of the translation rule.
	pub rule: Option<String>,
	/// Locales inspected during selection.
	pub chain: Vec<String>,
	/// Matching declaration when this translation duplicates another.
	pub copy: Option<String>,
}

/// Validation results for the requested locales and modules.
///
/// Both [`check()`](crate::check) and [`export()`](crate::export) return a report
/// when they can describe errors in the translations. Use [`Self::is_valid`]
/// to decide whether to proceed. [`Self::render`] includes grouped diagnostics,
/// and [`Self::causes`] exposes the original input errors when available.
#[derive(Debug, Default)]
pub struct CatalogReport {
	pub(crate) causes: Vec<crate::BuildError>,
	pub(crate) locales: Vec<String>,
	pub(crate) parents: BTreeMap<String, Option<String>>,
	pub(crate) rows: Vec<Decision>,
	pub(crate) errors: BTreeMap<String, BTreeSet<String>>,
	pub(crate) warnings: BTreeSet<String>,
	pub(crate) unknown: BTreeSet<(String, String)>,
}

impl CatalogReport {
	/// Original input errors retained alongside the grouped diagnostics.
	pub fn causes(&self) -> &[crate::BuildError] {
		&self.causes
	}

	/// Whether all requested modules passed validation. Warnings do not block delivery.
	pub fn is_valid(&self) -> bool {
		self.errors.is_empty()
	}

	pub(crate) fn error(&mut self, target: &str, message: impl Into<String>) {
		self.errors
			.entry(message.into())
			.or_default()
			.insert(target.to_owned());
	}

	/// Format the report as text.
	///
	/// | `view` | What it shows |
	/// | --- | --- |
	/// | `"check"` | Diagnostics and affected locales. |
	/// | `"tree"` or `"origins"` | Parent links and the source of each entry. |
	/// | `"copies"` | Repeated translations and locales that inherit them. |
	/// | `"summary"` | Counts for the selected catalog. |
	///
	/// For `"tree"`, `"origins"` and `"copies"`, pass an exact Fluent
	/// identifier as `key` to narrow the display. The validation scope stays
	/// the same.
	pub fn render(&self, view: &str, key: Option<&str>) -> String {
		let mut output = format!("locales: {}\n", self.locales.join(", "));

		for (locale, parent) in &self.parents {
			let _ = writeln!(
				output,
				"{locale} -> {}",
				parent.as_deref().unwrap_or("(root)")
			);
		}

		for (issue, locales) in &self.errors {
			let _ = writeln!(
				output,
				"error: {issue}\n  affected: {}",
				locales.iter().cloned().collect::<Vec<_>>().join(", ")
			);
		}
		if view != "summary" {
			let mut skipped = BTreeMap::<_, Vec<_>>::new();

			for (locale, module) in &self.unknown {
				skipped.entry(module).or_default().push(locale.as_str());
			}

			for (module, locales) in skipped {
				let _ = writeln!(
					output,
					"  skipped comparison for {module} in {}: invalid source module",
					locales.join(", ")
				);
			}
		}

		for warning in &self.warnings {
			let _ = writeln!(output, "warning: {warning}");
		}
		if view == "summary" {
			self.summary(&mut output);
		} else if matches!(view, "tree" | "origins" | "copies") {
			for row in self
				.rows
				.iter()
				.filter(|row| key.is_none_or(|wanted| wanted == row.key))
			{
				if view == "copies" {
					let Some(replacement) = &row.copy else {
						continue;
					};
					let dependents: Vec<_> = self
						.rows
						.iter()
						.filter(|other| {
							other.origin == Origin::Inherited
								&& other.source == row.locale
								&& other.module == row.module
								&& other.key == row.key
						})
						.map(|other| other.locale.as_str())
						.collect();
					let _ = writeln!(
						output,
						"{}/{} {} copy of {} at {} (inherited by: {})",
						row.locale,
						row.module,
						row.key,
						replacement,
						row.place,
						dependents.join(", ")
					);
					continue;
				}
				let _ = write!(
					output,
					"{}/{} {} {:?} {} [{}]",
					row.locale,
					row.module,
					row.key,
					row.origin,
					row.place,
					row.chain.join(" -> ")
				);
				if let Some(rule) = &row.rule {
					let _ = write!(output, " rule: {rule}");
				}
				output.push('\n');
			}
		}
		output
	}

	fn summary(&self, output: &mut String) {
		let mut groups = BTreeMap::new();
		for row in &self.rows {
			if !row.key.starts_with('-') {
				let counts = groups
					.entry((&row.locale, &row.module))
					.or_insert([0usize; 6]);
				counts[row.origin as usize] += 1;
			}
		}
		for ((locale, module), [local, inherited, original, missing, invalid, unchecked]) in groups
		{
			let total = local + inherited + original + missing + invalid + unchecked;
			let incomplete = if unchecked == 0 { "" } else { " incomplete" };
			let _ = writeln!(
				output,
				"{locale}/{module} Total={total} Local={local} Inherited={inherited} Original={original} Missing={missing} Invalid={invalid} Unchecked={unchecked}{incomplete}"
			);
		}
		for (locale, module) in &self.unknown {
			let _ = writeln!(
				output,
				"{locale}/{module} Total=unknown Unchecked=unknown incomplete"
			);
		}
	}
}
