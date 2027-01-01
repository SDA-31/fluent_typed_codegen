//! Restricted descriptors delegate to the verified full signature only after
//! checking availability. No getter exposes the underlying full owner.
use super::{last, signature};
use crate::{Attribute, Message, Module};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Ident, Path, parse_quote};

pub(super) fn leaf(module: &Module) -> TokenStream {
	let owner = last(module.type_path());
	let mut getters = Vec::new();
	let mut descriptors = Vec::new();

	for message in module.messages() {
		let getter = message.getter();
		let name = last(message.type_path());
		let doc = format!("Inspect the checked descriptor for `{}`.", message.key());
		getters.push(quote! {
			#[doc = #doc]
			pub fn #getter(&self) -> #name<'_> {
				#name::new(self)
			}
		});
		descriptors.push(descriptor(message, None, descriptors.len()));

		for attr in message.attributes() {
			descriptors.push(descriptor(message, Some(attr), descriptors.len()));
		}
	}

	quote! {
		/// Checked access to messages accepted during loading.
		#[doc(hidden)]
		pub mod __partial {
			use super::__fluent_codegen;

			/// A read-only module with checked message calls.
			#[derive(Clone, Debug)]
			pub struct __View {
				module: super::super::#owner,
				report: __fluent_codegen::PartialReport,
			}

			impl __View {
				pub(in super::super) fn new(
					module: super::super::#owner,
					report: __fluent_codegen::PartialReport,
				) -> Self {
					Self { module, report }
				}

				/// The language used for every accepted call.
				pub fn locale(&self) -> super::super::Locale {
					self.module.locale()
				}

				/// All exclusions from this version, including obsolete messages.
				pub fn report(&self) -> &__fluent_codegen::PartialReport {
					&self.report
				}

				#(#getters)*
			}

			#(#descriptors)*
		}
	}
}

fn descriptor(message: &Message, attribute: Option<&Attribute>, index: usize) -> TokenStream {
	let ty = last(attribute.map_or_else(|| message.type_path(), Attribute::type_path));
	let fields_ty = format_ident!("__Fields{ty}");
	let attrs: Vec<_> = message
		.attributes()
		.filter(|_| attribute.is_none())
		.collect();
	let fields: Vec<_> = attrs.iter().map(|attr| attr.field()).collect();
	let types: Vec<_> = attrs.iter().map(|attr| last(attr.type_path())).collect();
	let method = match attribute {
		Some(attr) => Some(attr.method()),
		None => message.value(),
	};
	let checked = method.map(|method| {
		let (mut sig, result) = signature(method, quote!(super::super));
		sig.ident = format_ident!("try_format");
		sig.output = parse_quote!(-> ::std::result::Result<#result, __fluent_codegen::FormatError>);
		let args = method.arguments().map(|(_, id, _)| id);
		let getter = message.getter();
		let field = attribute.map(|attr| {
			let name = attr.field();
			quote!(.#name)
		});

		quote! {
			/// Return the reason for exclusion or evaluate this call with Fluent.
			pub #sig {
				self.owner().report.__require(self.info)?;
				self.owner().module.#getter()#field.try_format(#(#args),*)
					.map_err(__fluent_codegen::FormatError::from)
			}
		}
	});

	quote! {
		/// Read-only metadata and attribute descriptors.
		#[doc(hidden)]
		#[derive(Clone, Copy, Debug)]
		pub struct #fields_ty<'owner> {
			owner: &'owner __View,
			/// The expected signature, available even for excluded messages.
			pub info: &'static __fluent_codegen::MessageInfo,
			#(
				/// Checked attribute of this message.
				pub #fields: #types<'owner>,
			)*
		}

		/// Checked descriptor bound to an immutable module.
		#[derive(Clone, Copy, Debug)]
		pub struct #ty<'owner>(#fields_ty<'owner>);

		impl<'owner> #ty<'owner> {
			fn new(owner: &'owner __View) -> Self {
				Self(#fields_ty {
					owner,
					info: &super::__MESSAGES[#index],
					#(#fields: #types::new(owner),)*
				})
			}

			/// The same restricted view that produced this descriptor.
			pub fn owner(&self) -> &'owner __View {
				self.0.owner
			}

			#checked
		}

		impl<'owner> ::std::ops::Deref for #ty<'owner> {
			type Target = #fields_ty<'owner>;

			fn deref(&self) -> &Self::Target {
				&self.0
			}
		}
	}
}

pub(crate) fn group(
	owner: &Ident,
	storage: &Ident,
	fields: &[Ident],
	types: &[Path],
) -> TokenStream {
	quote! {
		mod #storage {
			/// Read-only navigation over independently checked children.
			#[derive(Clone, Debug)]
			pub struct View {
				pub(super) locale: super::Locale,
				#(pub(super) #fields: super::Partial<super::#types>,)*
			}
		}

		impl __PartialScope for #owner {
			type View = #storage::View;
		}

		impl #storage::View {
			/// The language of the group.
			pub fn locale(&self) -> Locale {
				self.locale
			}

			#(
				/// Borrow the checked view of this child.
				#[allow(clippy::should_implement_trait)]
				pub fn #fields(&self) -> &Partial<#types> {
					&self.#fields
				}
			)*
		}

		impl #owner {
			/// Share the same parsed data through checked accessors.
			#[doc(hidden)]
			pub fn __as_partial(&self) -> Partial<Self> {
				#storage::View {
					locale: self.locale(),
					#(#fields: self.#fields.__as_partial(),)*
				}
			}

			/// Assemble checked children of the same locale.
			#[doc(hidden)]
			pub fn __from_partial_parts(
				locale: Locale, #(#fields: Partial<#types>,)*
			) -> ::std::result::Result<Partial<Self>, LoadError> {
				if false #(|| #fields.locale() != locale)* {
					return ::std::result::Result::Err(LoadError::LocaleMismatch);
				}

				::std::result::Result::Ok(Self::__from_selected_partial_parts(locale, #(#fields,)*))
			}

			/// Assemble checked children whose languages the integration selected separately.
			#[doc(hidden)]
			pub fn __from_selected_partial_parts(
				locale: Locale, #(#fields: Partial<#types>,)*
			) -> Partial<Self> {
				#storage::View { locale, #(#fields,)* }
			}
		}
	}
}
