//! Locale declarations belong to preparation. Runtime manifests only address ready modules.
use super::catalog::{parse_document, string_field};
use crate::ConfigField;
use fluent_typed::prelude::LanguageIdentifier;
use std::collections::{BTreeMap, BTreeSet};
use toml_edit::Item;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Inheritance {
	Automatic,
	Root,
	Explicit,
}

pub(crate) struct LocaleSettings {
	pub(crate) id: LanguageIdentifier,
	pub(crate) inheritance: Inheritance,
	parent: Option<String>,
}

impl LocaleSettings {
	fn directory(tag: &str) -> Result<Self, String> {
		Ok(Self {
			id: identifier(tag, "locale directory")?,
			inheritance: Inheritance::Automatic,
			parent: None,
		})
	}

	fn declaration(tag: &str, item: &Item) -> Result<Self, String> {
		let path = format!("locales.{tag}");
		let id = identifier(tag, &path)?;
		let table = item
			.as_table_like()
			.ok_or_else(|| format!("{path}: expected a table"))?;
		let mut inheritance = Inheritance::Automatic;
		let mut parent = None;

		for (key, value) in table.iter() {
			match key {
				"inheritance" => {
					let mode = value
						.as_str()
						.ok_or_else(|| format!("{path}.inheritance: expected a string"))?;
					inheritance = match mode {
						"automatic" => Inheritance::Automatic,
						"root" => Inheritance::Root,
						"explicit" => Inheritance::Explicit,
						_ => {
							return Err(format!(
								"{path}.inheritance: expected 'automatic', 'root' or 'explicit', found {mode:?}"
							));
						}
					};
				}
				"parent" => {
					let value = value
						.as_str()
						.ok_or_else(|| format!("{path}.parent: expected a string"))?;
					parent = Some(value.to_owned());
				}
				_ => {
					return Err(format!(
						"{path}.{key}: unknown field, expected inheritance or parent"
					));
				}
			}
		}

		Ok(Self {
			id,
			inheritance,
			parent,
		})
	}

	pub(crate) fn has_override(&self) -> bool {
		self.parent.is_some()
	}

	/// Validate an edge only when following its branch, even for a fully local module.
	pub(crate) fn declared_parent(&self, tag: &str) -> Result<Option<&str>, String> {
		let Some(parent) = self.parent.as_deref() else {
			return Ok(None);
		};
		let path = format!("locales.{tag}.parent");

		if self.inheritance == Inheritance::Root {
			return Err(format!("{path}: a root locale cannot have a parent"));
		}

		identifier(parent, &path)?;

		if parent == tag {
			return Err(format!("{path}: a locale cannot be its own parent"));
		}

		Ok(Some(parent))
	}
}

pub(crate) fn locale_settings(
	source: &str,
	directories: &BTreeSet<String>,
) -> Result<BTreeMap<String, LocaleSettings>, String> {
	let document = parse_document(source).map_err(|error| error.to_string())?;
	let mut locales = BTreeMap::new();

	for field in [ConfigField::SourceLanguage, ConfigField::DefaultLanguage] {
		if document.contains_key(field.as_ref()) {
			let tag =
				string_field(document.as_table(), field).map_err(|error| error.to_string())?;
			identifier(&tag, field.as_ref())?;
		}
	}

	for tag in directories {
		locales.insert(tag.clone(), LocaleSettings::directory(tag)?);
	}

	let Some(declarations) = document.get("locales") else {
		return Ok(locales);
	};
	let table = declarations
		.as_table_like()
		.ok_or_else(|| "locales: expected a table of locale declarations".to_owned())?;

	for (tag, item) in table.iter() {
		locales.insert(tag.to_owned(), LocaleSettings::declaration(tag, item)?);
	}

	Ok(locales)
}

pub(crate) fn identifier(tag: &str, path: &str) -> Result<LanguageIdentifier, String> {
	let id = tag
		.parse::<LanguageIdentifier>()
		.map_err(|error| format!("{path}: invalid locale {tag:?}: {error}"))?;
	let canonical = id.to_string();

	if tag != canonical {
		return Err(format!(
			"{path}: locale {tag:?} must use canonical spelling {canonical:?}"
		));
	}

	// DataLocale keeps only the first variant. The generated langid! also requires at most one.
	if id.variants.len() > 1 {
		return Err(format!(
			"{path}: locale {tag:?} has multiple variants, only one is supported"
		));
	}

	Ok(id)
}
