fluent_typed_codegen::translations!(mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
	let locale = texts::Locale::default();
	let menu = match std::env::args_os().nth(1) {
		Some(path) => texts::Menu::new(locale, std::fs::read(path)?)?,
		None => texts::Menu::from_manifest(locale, &texts::embed_manifest!())?,
	};

	println!("{}", menu.msg_product());
	println!("{} — {}", menu.msg_play(), menu.msg_play_tooltip());
	println!("{}", menu.msg_quit());
	println!("{}", menu.msg_welcome("Ada"));
	println!("{}", menu.msg_harvest());
	Ok(())
}
