use super::Fixture;
use crate::{CatalogBuildOptions, CatalogSchema, Extension};

#[test]
fn schema_borrows_current_results_and_groups_the_same_methods() {
	struct Probe;
	impl Extension for Probe {
		fn filename(&self) -> &str {
			"review.rs"
		}

		fn schema_items(
			&self,
			schema: &CatalogSchema<'_>,
		) -> Result<Vec<syn::Item>, Box<dyn std::error::Error>> {
			assert_eq!(schema.config().default_language, "es-MX");
			assert_eq!(schema.parents()["es-MX"].as_deref(), Some("es"));
			assert!(schema.bytes("xx", "menu.ftl").is_none());
			assert!(
				std::str::from_utf8(schema.bytes("es-MX", "menu.ftl").unwrap())
					.unwrap()
					.contains("Menú")
			);
			assert!(
				schema
					.definitions()
					.iter()
					.any(|d| d.key == "-brand" && d.line > 0)
			);
			assert!(
				schema
					.origins()
					.iter()
					.any(|d| d.locale == "es-MX" && d.key == "title" && d.source == "es")
			);
			let module = schema.modules().next().unwrap();
			assert_eq!(module.path(), "menu.ftl");
			let methods: Vec<_> = module.methods().collect();
			let messages: Vec<_> = module.messages().collect();
			assert_eq!(methods.len(), 3);
			assert_eq!(
				messages.iter().map(|m| m.key()).collect::<Vec<_>>(),
				["group", "title"]
			);
			assert!(messages[0].value().is_none());
			assert_eq!(messages[1].getter(), "dsc_title");
			assert!(std::ptr::eq(messages[1].value().unwrap(), methods[1]));
			let tip = messages[1].attributes().next().unwrap();
			assert_eq!(tip.name(), "tooltip");
			assert_eq!(tip.field(), "tooltip");
			assert!(std::ptr::eq(tip.method(), methods[2]));
			Ok(Vec::new())
		}
	}

	let fixture = Fixture::new();
	let settings = super::settings();
	fixture.write(
		"data/strings/localization.toml",
		"source-language='en'\ntranslations-directory='base'\n[locales.es-MX]\nparent='es'\n",
	);
	let options = CatalogBuildOptions::default()
		.with_startup_language("es-MX")
		.with_translations_directory("other");
	for reverse in [false, true] {
		for language in if reverse {
			&["en", "es", "fr"][..]
		} else {
			&["en", "es"][..]
		} {
			let title = "title = Menú { -brand }\n    .tooltip = Play\n";
			let group = "group =\n    .label = Hi\n-brand = Brand\n";
			let text = if reverse {
				format!("{group}{title}")
			} else {
				format!("{title}{group}")
			};
			fixture.write(&format!("data/strings/other/{language}/menu.ftl"), &text);
		}
		super::super::pipeline::generate_inner(
			&fixture.0,
			&fixture.0.join("out"),
			&settings,
			&options,
			Some(&Probe),
		)
		.unwrap();
	}
}

#[test]
fn delivery_types_are_identical_for_extensions_embedding_and_export() {
	struct Probe;

	impl Extension for Probe {
		fn filename(&self) -> &str {
			"delivery.rs"
		}

		fn schema_items(
			&self,
			schema: &CatalogSchema<'_>,
		) -> Result<Vec<syn::Item>, Box<dyn std::error::Error>> {
			let bytes = schema.bytes("es-MX", "menu.ftl").unwrap();
			let text = std::str::from_utf8(bytes)?;
			assert!(text.contains("# @arg $name (String)"), "{text}");
			assert!(text.contains("# @arg .tooltip $name (String)"), "{text}");
			assert!(!text.contains("@arg $icon"));
			let literal = syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
			Ok(vec![
				syn::parse_quote!(pub const DELIVERED: &[u8] = #literal;),
			])
		}
	}

	let fixture = Fixture::new();
	let settings = super::settings();
	fixture.write(
		"data/strings/localization.toml",
		"source-language='en'\ntranslations-directory='ftl'\n[locales.es-MX]\nparent='es'\n",
	);

	for lang in ["en", "es"] {
		fixture.write(&format!("data/strings/ftl/{lang}/menu.ftl"),
			"# $name (String) - Display name.\ntitle = Hi { $name }\n    .tooltip = Welcome { $name }\n# $icon (Element) - Icon.\nhint = Use { $icon } now\n");
	}

	let out = fixture.0.join("out");
	let pack = fixture.0.join("pack");
	crate::generate_with_extension(&fixture.0, &out, &settings, &Probe).unwrap();
	let catalog = fixture.0.join(&settings.manifest);
	assert!(crate::export(&catalog, &pack).unwrap().is_valid());
	let delivered = std::fs::read(pack.join("es-MX/menu.ftl")).unwrap();
	assert_eq!(
		delivered,
		std::fs::read(out.join("prepared/es-MX/menu.ftl")).unwrap()
	);
	let source = std::fs::read_to_string(out.join("delivery.rs")).unwrap();
	let tree = syn::parse_file(&source).unwrap();
	let constant = tree
		.items
		.iter()
		.find_map(|item| match item {
			syn::Item::Const(item) if item.ident == "DELIVERED" => Some(item),
			_ => None,
		})
		.unwrap();
	let syn::Expr::Lit(value) = constant.expr.as_ref() else {
		panic!()
	};
	let syn::Lit::ByteStr(bytes) = &value.lit else {
		panic!()
	};
	assert_eq!(bytes.value(), delivered);
}
