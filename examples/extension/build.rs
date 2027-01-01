use fluent_typed_codegen::{
	CatalogBuildOptions, CatalogSchema, Extension, build_with_extension,
	syn::{Item, parse_quote},
};
use std::{error::Error, process::ExitCode};

struct Titles;

impl Extension for Titles {
	fn filename(&self) -> &str {
		"adapter.rs"
	}

	fn schema_items(&self, schema: &CatalogSchema<'_>) -> Result<Vec<Item>, Box<dyn Error>> {
		let mut items = vec![parse_quote! {
			/// A screen with a title that needs no arguments.
			pub trait HasTitle {
				/// Format this screen's title.
				fn title(&self)->String;
			}
		}];
		let mut calls: Vec<fluent_typed_codegen::syn::Expr> = Vec::new();

		for module in schema.modules() {
			let Some(title) = module.messages().find(|m| m.key() == "title") else {
				continue;
			};
			let Some(value) = title.value() else { continue };

			if value.arguments().len() != 0 || *value.result() != parse_quote!(String) {
				continue;
			}

			if !title.attributes().any(|attr| attr.name() == "tooltip") {
				return Err(format!("{}: title needs a .tooltip", module.path()).into());
			}

			let ty = module.type_path();
			let method = value.ident();
			items.push(parse_quote! {
				impl HasTitle for #ty {
					fn title(&self)->String {
						self.#method()
					}
				}
			});
			let accessors = module.accessors();
			calls.push(parse_quote!(HasTitle::title(self #(.#accessors())*)));
		}

		items.push(parse_quote! {
			impl Translations {
				/// Format the titles of all screens that don't need an argument.
				pub fn titles(&self)->impl Iterator<Item=String> {
					[#(#calls),*].into_iter()
				}
			}
		});

		Ok(items)
	}
}

fn main() -> ExitCode {
	build_with_extension(CatalogBuildOptions::default(), &Titles)
}
