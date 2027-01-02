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
	let ftl = crate::generation::ftl::accessor(sources);
	let startup = &sources.configuration.default_language;
	let (_, source) = names(&sources.configuration.source_language)?;
	let source = format_ident!("{source}");
	let capacity = crate::CUSTOM_LOCALE_BYTES;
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
		/// Normalized tag of an external language.
		#[doc(inline)]
		pub use self::__custom_locale::CustomLocale;

		// Keep construction private even when the generated module has extension items.
		mod __custom_locale {
			use super::{__fluent_codegen, fluent_typed, Locale};

			/// A normalized external language identifier of at most 35 ASCII bytes.
			///
			/// Parse a [`Locale`] to construct this value. The fixed size keeps [`Locale`]
			/// copyable and meets the minimum buffer size in RFC 5646 §4.4.1. Longer
			/// external tags are rejected without truncation.
			#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
			pub struct CustomLocale(__fluent_codegen::__LocaleTag);

			impl ::std::convert::AsRef<str> for CustomLocale {
				fn as_ref(&self) -> &str {
					self.0.as_str()
				}
			}

			impl ::std::fmt::Display for CustomLocale {
				fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
					f.write_str(self.as_ref())
				}
			}

			impl ::std::str::FromStr for Locale {
				type Err = ::std::string::String;

				fn from_str(value: &str) -> ::std::result::Result<Self, Self::Err> {
					let tag = value.parse::<fluent_typed::prelude::LanguageIdentifier>()
						.map_err(|error| ::std::format!("invalid language identifier {value:?}: {error}"))?
						.to_string();

					match tag.as_str() {
						#(#languages => ::std::result::Result::Ok(Self::#identifiers),)*
						_ => __fluent_codegen::__LocaleTag::try_from_str(&tag)
							.map(|value| Self::Custom(CustomLocale(value)))
							.map_err(|_| ::std::format!("external language identifier exceeds {} bytes: {tag}", #capacity)),
					}
				}
			}
		}

		/// A language identifier. Parsing a tag does not check for installed files.
		/// `Locale::default()` selects the build-time `default-language`,
		/// or `source-language` when the startup language is omitted.
		#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
		pub enum Locale {
			#(#declarations)*
			/// A valid language identifier absent from the compiled inventory.
			Custom(CustomLocale),
		}

		impl ::std::convert::AsRef<str> for Locale {
			fn as_ref(&self) -> &str {
				match self {
					#(Self::#identifiers => #languages,)*
					Self::Custom(tag) => tag.as_ref(),
				}
			}
		}

		impl ::std::fmt::Display for Locale {
			fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
				f.write_str(self.as_ref())
			}
		}

		impl Locale {
			/// Language whose Fluent files define the typed API.
			/// The startup language selected by `Self::default()` may differ.
			pub const SOURCE: Self = Self::#source;

			#ftl

			/// Iterate over compiled languages.
			pub fn iter() -> ::std::slice::Iter<'static, Self> {
				[#(Self::#identifiers,)*].iter()
			}
		}
	})
}
