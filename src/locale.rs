//! One locale selector for every generated module; no fixed language allowlist.
use crate::{BuildError, discovery::CatalogSources, tree::names};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use std::collections::BTreeMap;

pub(super) fn variants<'a>(
	languages: impl Iterator<Item = &'a String>,
) -> Result<BTreeMap<String, String>, BuildError> {
	let mut variants = BTreeMap::new();

	for language in languages {
		let (_, variant) = names(language)?;

		if let Some(previous) = variants.insert(variant.clone(), language.clone())
			&& previous != *language
		{
			return Err(BuildError::LocaleCollision {
				first: previous,
				second: language.clone(),
				variant,
			});
		}
	}

	Ok(variants)
}

pub(super) fn render(sources: &CatalogSources) -> Result<TokenStream, BuildError> {
	let variants = variants(sources.parents.keys())?;
	let startup = &sources.configuration.default_language;
	let identifiers: Vec<_> = variants
		.keys()
		.map(|variant| format_ident!("{variant}"))
		.collect();
	let languages: Vec<_> = variants.values().collect();
	let declarations = identifiers
		.iter()
		.zip(&languages)
		.map(|(ident, &language)| {
			let description = format!("`{language}`.");
			let default_attribute = (language == startup).then(|| quote!(#[default]));

			quote! {
				#[doc = #description]
				#default_attribute
				#ident,
			}
		});

	Ok(quote! {
		/// Compiled locales. `Locale::default()` selects the build-time `default-language`,
		/// or `source-language` when the startup language is omitted.
		#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
		pub enum Locale {
			#(#declarations)*
		}

		impl ::std::convert::AsRef<str> for Locale {
			fn as_ref(&self) -> &str {
				match self {
					#(Self::#identifiers => #languages,)*
				}
			}
		}

		impl ::std::fmt::Display for Locale {
			fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
				f.write_str(self.as_ref())
			}
		}

		impl ::std::str::FromStr for Locale {
			type Err = ::std::string::String;

			fn from_str(value: &str) -> ::std::result::Result<Self, Self::Err> {
				match value {
					#(#languages => ::std::result::Result::Ok(Self::#identifiers),)*
					_ => ::std::result::Result::Err(format!("unknown compiled language: {value}")),
				}
			}
		}

		impl Locale {
			/// Iterate over compiled languages.
			pub fn iter() -> ::std::slice::Iter<'static, Self> {
				[#(Self::#identifiers,)*].iter()
			}
		}
	})
}
