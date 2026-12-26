//! Resolve parent edges against the full inventory before selecting modules or messages.
use crate::configuration::{Inheritance, LocaleSettings, locale_settings};
use icu_locale_fallback::{LocaleFallbacker, LocaleFallbackerWithConfig};
use std::collections::{BTreeMap, BTreeSet};

/// Keep every known tag in the result. A scoped check follows only the requested chain.
pub(crate) fn resolve(
	toml: &str,
	languages: &BTreeSet<String>,
	selected: Option<&str>,
) -> Result<BTreeMap<String, Option<String>>, String> {
	let locales = locale_settings(toml, languages)?;

	if let Some(target) = selected
		&& !locales.contains_key(target)
	{
		return Err(format!("unknown locale {target:?}"));
	}

	let fallbacker = LocaleFallbacker::new().for_config(Default::default());
	let mut parents = BTreeMap::new();

	for target in locales.keys() {
		if selected.is_some_and(|tag| tag != target) {
			continue;
		}

		let mut path = Vec::new();
		let mut next = Some(target.as_str());

		while let Some(tag) = next {
			if parents.contains_key(tag) {
				// A previous walk completed this suffix, unless the repeated tag is on this walk.
				if let Some(start) = path.iter().position(|&ancestor| ancestor == tag) {
					let cycle = &path[start..];
					let setting = cycle
						.iter()
						.find(|&&name| locales[name].has_override())
						.map_or_else(
							|| "locales".to_owned(),
							|name| format!("locales.{name}.parent"),
						);
					return Err(format!(
						"{setting}: inheritance cycle: {} -> {tag}",
						cycle.join(" -> ")
					));
				}

				break;
			}

			path.push(tag);
			next = direct_parent(tag, &locales, &fallbacker)?;
			parents.insert(tag.to_owned(), next.map(str::to_owned));
		}
	}

	if selected.is_some() {
		for tag in locales.into_keys() {
			parents.entry(tag).or_default();
		}
	}

	Ok(parents)
}

fn direct_parent<'a>(
	tag: &str,
	locales: &'a BTreeMap<String, LocaleSettings>,
	fallbacker: &LocaleFallbackerWithConfig<'_>,
) -> Result<Option<&'a str>, String> {
	let locale = &locales[tag];

	if let Some(parent) = locale.declared_parent(tag)? {
		if !locales.contains_key(parent) {
			return Err(format!(
				"locales.{tag}.parent: unknown parent locale {parent:?}"
			));
		}

		return Ok(Some(parent));
	}

	if locale.inheritance != Inheritance::Automatic {
		return Ok(None);
	}

	// ICU may already have normalized the first candidate (e.g. zh-Hans to zh).
	// Compare each candidate with exact project names and keep the target's original tag.
	let mut chain = fallbacker.fallback_for((&locale.id).into());

	while !chain.get().is_unknown() {
		let candidate = chain.get().to_string();

		if candidate != tag
			&& let Some((name, settings)) = locales.get_key_value(&candidate)
			&& settings.inheritance != Inheritance::Explicit
		{
			return Ok(Some(name));
		}

		chain.step();
	}

	Ok(None)
}
