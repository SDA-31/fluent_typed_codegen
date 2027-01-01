//! Constructors preserve source ownership until the Fluent resource takes its buffer.
use proc_macro2::TokenStream;
use quote::quote;
use syn::Ident;

pub(super) fn render(
	implementation: &Ident,
	descriptors: &Ident,
	module: &str,
	entries: Vec<TokenStream>,
) -> TokenStream {
	quote! {
		/// Logical FTL path below a locale, independent of runtime storage.
		pub const PATH: &'static str = #module;

		/// Language represented by this immutable module.
		pub fn locale(&self) -> Locale {
			self.1
		}

		/// Validate and parse FTL, taking ownership of its source buffer.
		///
		/// `Vec<u8>` and `String` transfer their allocation; slices are copied once.
		/// Validation and parsing still allocate their own structures.
		///
		/// # Errors
		/// Rejects invalid or incompatible FTL. No input borrow is retained.
		pub fn new(locale: Locale, bytes: impl ::std::convert::Into<::std::vec::Vec<u8>>) -> ::std::result::Result<Self, LoadError> {
			let bytes = bytes.into();
			Self::__validate_for_locale(locale, &bytes)?;
			Self::new_unchecked(locale, bytes)
		}

		/// Load a file for checked use, retaining a report of excluded messages.
		///
		/// # Errors
		/// Rejects invalid files and nonempty contracts with no usable messages.
		pub fn new_partial(locale: Locale, bytes: impl ::std::convert::Into<::std::vec::Vec<u8>>) -> ::std::result::Result<Partial<Self>, LoadError> {
			Self::__accept(locale, bytes, true).map(|(_, view)| view)
		}

		/// Share a single parsed bundle between consumers of this file.
		#[doc(hidden)]
		pub fn __accept(
			locale: Locale,
			bytes: impl ::std::convert::Into<::std::vec::Vec<u8>>,
			allow_partial: bool,
		) -> ::std::result::Result<(::std::option::Option<Self>, Partial<Self>), LoadError> {
			if !allow_partial {
				let module = Self::new(locale, bytes)?;
				let view = module.__as_partial();

				return ::std::result::Result::Ok((::std::option::Option::Some(module), view));
			}

			let bytes = bytes.into();
			let report = __fluent_codegen::__accept_module(
				Self::PATH,
				&bytes,
				&[#(#entries,)*],
				#descriptors::__MESSAGES,
				#implementation::MESSAGE_CONTRACTS,
			).map_err(|source| LoadError::Module {
				locale: ::std::option::Option::Some(locale),
				path: Self::PATH.into(),
				source,
			})?;

			let module = Self::new_unchecked(locale, bytes)?;
			let full = report.is_empty().then(|| module.clone());
			let view = #descriptors::__partial::__View::new(module, report);

			::std::result::Result::Ok((full, view))
		}

		/// Project a complete catalog into its checked view.
		#[doc(hidden)]
		pub fn __as_partial(&self) -> Partial<Self> {
			#descriptors::__partial::__View::new(self.clone(), __fluent_codegen::PartialReport::__complete(Self::PATH))
		}

		/// Parse FTL without checking its generated message contract.
		///
		/// `Vec<u8>` and `String` transfer their allocation; slices are copied once.
		/// This is safe Rust, but incompatible messages may cause accessor panics
		/// or formatting failures. No input borrow is retained.
		///
		/// # Errors
		/// Rejects invalid UTF-8 or Fluent syntax.
		pub fn new_unchecked(locale: Locale, bytes: impl ::std::convert::Into<::std::vec::Vec<u8>>) -> ::std::result::Result<Self, LoadError> {
			#implementation::L10nLanguage::new(locale, bytes)
				.map(|catalog| Self(::std::sync::Arc::new(catalog), locale))
				.map_err(|error| LoadError::Module {
					locale: ::std::option::Option::Some(locale),
					path: Self::PATH.into(),
					source: __fluent_codegen::ModuleLoadError::Upstream(::std::boxed::Box::new(error)),
				})
		}

		/// Check the module contract without retaining a parsed catalog.
		///
		/// Parsing uses temporary allocations; a later constructor parses again.
		///
		/// # Errors
		/// Rejects invalid UTF-8, syntax, duplicate declarations and changed public
		/// contracts. References must resolve without cycles, even in unused terms.
		pub fn validate(bytes: &[u8]) -> ::std::result::Result<(), LoadError> {
			__fluent_codegen::__validate_module(
				bytes,
				&[#(#entries,)*],
				#descriptors::__MESSAGES,
				#implementation::MESSAGE_CONTRACTS,
			).map_err(|source| LoadError::Module {
				locale: ::std::option::Option::None,
				path: Self::PATH.into(),
				source,
			})
		}

		fn __validate_for_locale(locale: Locale, bytes: &[u8]) -> ::std::result::Result<(), LoadError> {
			Self::validate(bytes).map_err(|error| match error {
				LoadError::Module { path, source, .. } => LoadError::Module {
					locale: ::std::option::Option::Some(locale), path, source,
				},
				other => other,
			})
		}

		/// Read and validate this module from an explicit file or embedded manifest.
		/// File buffers are consumed; embedded bytes are copied into the parsed resource.
		///
		/// # Errors
		/// Returns source, UTF-8, syntax or message-contract diagnostics.
		pub fn from_manifest(locale: Locale, manifest: &LocalizationManifest) -> ::std::result::Result<Self, LoadError> {
			Self::new(locale, manifest.read(locale.as_ref(), Self::PATH)?.into_owned())
		}
	}
}
