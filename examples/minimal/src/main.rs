fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), texts::LoadError> {
	let manifest = texts::embed_manifest!();
	let translations = texts::Translations::from_manifest(texts::Locale::default(), &manifest)?;

	println!("{}", translations.presentation().hud().msg_greeting("Ada"));
	Ok(())
}
