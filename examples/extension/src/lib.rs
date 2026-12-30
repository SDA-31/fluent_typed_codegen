//! Screen titles selected by a build-time extension.

/// The extended catalog. The standard macro would include the plain catalog.
#[allow(dead_code, clippy::derivable_impls, clippy::too_many_arguments)]
pub mod texts {
	use fluent_typed_codegen as __fluent_codegen;
	use fluent_typed_codegen::{fluent_syntax, fluent_typed};

	include!(concat!(env!("OUT_DIR"), "/adapter.rs"));
}

/// Embed the inventory, map and profile translations for this example.
pub fn manifest() -> texts::LocalizationManifest {
	texts::embed_manifest!()
}

#[cfg(test)]
mod tests {
	use super::texts::{self, HasTitle};

	#[test]
	fn only_titles_without_parameters_enter_the_iterator() {
		let manifest = texts::embed_manifest!();
		for &locale in texts::Locale::iter() {
			let catalog = texts::Translations::from_manifest(locale, &manifest).unwrap();
			assert_eq!(catalog.inventory().title(), catalog.inventory().msg_title());
			assert_eq!(catalog.map().title(), catalog.map().msg_title());
			assert_eq!(
				catalog.titles().collect::<Vec<_>>(),
				[catalog.inventory().msg_title(), catalog.map().msg_title()]
			);
			assert!(catalog.profile().msg_title("Ada").contains("Ada"));
		}
	}
}

/// Format the tooltip attached to the inventory title.
///
/// The descriptor borrows the inventory, so the tooltip can outlive
/// the temporary title descriptor.
pub fn inventory_hint(inventory: &texts::Inventory) -> String {
	let hint = inventory.dsc_title().tooltip;
	hint.format()
}
