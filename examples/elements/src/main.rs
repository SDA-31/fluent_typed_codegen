fluent_typed_codegen::translations!(mod texts);

fn main() -> Result<(), texts::LoadError> {
	let manifest = texts::embed_manifest!();

	for &locale in texts::Locale::iter() {
		let translations = texts::Translations::from_manifest(locale, &manifest)?;
		let prompt: texts::presentation::HudPrompt = translations.presentation().hud().msg_prompt();

		println!("{}[E]{}", prompt.s0, prompt.s1);
	}

	Ok(())
}
