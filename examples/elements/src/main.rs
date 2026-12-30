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

#[cfg(test)]
mod tests {
	use super::texts;

	#[test]
	fn formatting_the_descriptor_keeps_both_text_segments() {
		let manifest = texts::embed_manifest!();
		for &locale in texts::Locale::iter() {
			let catalog = texts::Translations::from_manifest(locale, &manifest).unwrap();
			let hud = catalog.presentation().hud();
			let direct = hud.msg_prompt();
			let result: texts::presentation::HudPrompt = hud.dsc_prompt().format();
			assert_eq!(hud.dsc_prompt().try_format().unwrap(), direct);
			assert_eq!((result.s0, result.s1), (direct.s0, direct.s1));
		}
	}
}
