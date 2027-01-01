use fluent_codegen_extension::texts;

fn main() -> Result<(), texts::LoadError> {
	let manifest = fluent_codegen_extension::manifest();

	for &locale in texts::Locale::iter() {
		let catalog = texts::Translations::from_manifest(locale, &manifest)?;

		for title in catalog.titles() {
			println!("{title}");
		}
		println!("{}", catalog.profile().msg_title("Ada"));
	}

	Ok(())
}
