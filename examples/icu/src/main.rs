use icu_decimal::{DecimalFormatter, input::Decimal};
use icu_locale_core::Locale;
use icu_plurals::{PluralCategory, PluralRules};

fluent_typed_codegen::translations!(mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
	let manifest = texts::embed_manifest!();
	let amounts = [
		Decimal::from(1),
		"1.0".parse()?, // Preserve the visible fraction for both ICU4X services.
		Decimal::from(5),
		Decimal::from(22),
	];

	for &locale in texts::Locale::iter() {
		let translations = texts::Translations::from_manifest(locale, &manifest)?;
		let language: Locale = locale.as_ref().parse()?;
		let formatter = DecimalFormatter::try_new((&language).into(), Default::default())?;
		let rules = PluralRules::try_new_cardinal((&language).into())?;

		for amount in &amounts {
			let plural = plural_key(rules.category_for(amount));
			let value = formatter.format_to_string(amount);

			println!("{}", translations.numbers().msg_remaining(plural, value));
		}
	}

	Ok(())
}

/// Convert ICU4X's category to the corresponding Fluent variant key.
fn plural_key(category: PluralCategory) -> &'static str {
	match category {
		PluralCategory::Zero => "zero",
		PluralCategory::One => "one",
		PluralCategory::Two => "two",
		PluralCategory::Few => "few",
		PluralCategory::Many => "many",
		PluralCategory::Other => "other",
	}
}
