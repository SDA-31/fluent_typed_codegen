//! Project checked Fluent calls onto read-only, instance-bound descriptors.
mod fallible;
mod partial;

pub(super) use partial::group;

use crate::{ArgumentKind, Attribute, Message, Method, Module};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Ident, Path, Type, parse_quote};

fn last(path: &Path) -> &Ident {
	&path.segments.last().unwrap().ident
}

fn metadata(key: &str, method: Option<&Method>) -> TokenStream {
	let value = method.is_some();
	let attribute = match method.and_then(Method::attribute) {
		Some(name) => quote!(::std::option::Option::Some(#name)),
		None => quote!(::std::option::Option::None),
	};
	let arguments = method.into_iter().flat_map(Method::arguments).map(|(name, parameter, kind)| {
        let parameter = parameter.to_string();
        let kind = format_ident!("{kind:?}");
        quote!(__fluent_codegen::ArgumentInfo { name: #name, parameter: #parameter, kind: __fluent_codegen::ArgumentKind::#kind })
    });
	let elements = method.into_iter().flat_map(|m| &m.elements).map(
		|(name, is_term)| quote!(__fluent_codegen::ElementInfo { name: #name, is_term: #is_term }),
	);

	quote!(__fluent_codegen::MessageInfo {
		key: #key, attribute: #attribute, arguments: &[#(#arguments),*],
		elements: &[#(#elements),*], __has_value: #value,
	})
}

// Only signatures verified against the selected upstream version reach this point.
fn signature(method: &Method, namespace: TokenStream) -> (syn::Signature, Type) {
	let mut signature = method.signature().clone();
	signature.ident = format_ident!("format");
	let mut generics = signature.generics.type_params_mut();
	for (_, _, kind) in method.arguments() {
		let bound = match kind {
			ArgumentKind::Boolean => continue,
			ArgumentKind::String => parse_quote!(::std::convert::AsRef<::std::primitive::str>),
			ArgumentKind::Number => parse_quote!(
				::std::convert::Into<__fluent_codegen::fluent_typed::prelude::FluentNumber>
			),
			ArgumentKind::Value => parse_quote!(
				::std::convert::Into<__fluent_codegen::fluent_typed::prelude::FluentValue<'a>>
			),
		};
		generics.next().unwrap().bounds[0] = bound;
	}

	let result: Type = if method.elements.is_empty() {
		parse_quote!(::std::string::String)
	} else {
		let Type::Path(ty) = method.result() else {
			unreachable!()
		};
		let ty = last(&ty.path);
		parse_quote!(#namespace::#ty)
	};
	signature.output = parse_quote!(-> #result);
	(signature, result)
}

fn formatter(method: &Method, implementation: &Ident, standalone: bool) -> TokenStream {
	let (signature, result) = signature(method, quote!(super));
	let direct = method.ident();
	let parameters = method.arguments().map(|(_, id, _)| id);
	let mut checked = signature.clone();
	checked.ident = format_ident!("try_format");
	checked.output =
		parse_quote!(-> ::std::result::Result<#result, __fluent_codegen::fluent_typed::L10nError>);
	let body = fallible::body(method, implementation, &result);
	let docs = format!("Format this translation with the same arguments as `{direct}`.");
	let forwarding = quote! {
		#[doc = #docs]
		///
		/// # Panics
		///
		/// The direct accessor can panic on a lookup or formatting error.
		/// Use [`try_format`](Self::try_format) to handle these errors.
		pub #signature {
			self.owner().#direct(#(#parameters),*)
		}
	};
	let forwarding = if standalone {
		quote!(__fluent_codegen::__descriptor_format! { #forwarding })
	} else {
		forwarding
	};

	quote! {
		#forwarding

		/// Format this translation with the same arguments and output as [`format`](Self::format).
		///
		/// # Errors
		///
		/// Returns a Fluent error if the lookup fails, formatting fails or the
		/// resolved elements do not match the generated result.
		pub #checked {
			#body
		}
	}
}

fn description(message: &Message, attribute: Option<&Attribute>) -> String {
	let key = message.key();
	if let Some(attribute) = attribute {
		return format!("Attribute `{key}.{}`.", attribute.name());
	}

	let mut docs = format!("Descriptor for `{key}`.");
	if message.attributes().len() > 0 {
		docs.push_str("\n\n# Attributes\n\n");
		for attr in message.attributes() {
			let params = attr
				.method()
				.arguments()
				.map(|(_, p, _)| p.to_string())
				.collect::<Vec<_>>()
				.join(", ");
			let field = attr.field();
			let ty = last(attr.type_path());
			docs.push_str(&format!(
				"- `.{}` — [`{field}.format({params})`]({ty}::format)\n",
				attr.name()
			));
		}
	}
	docs
}

#[derive(Default)]
struct Output {
	info: Vec<TokenStream>,
	views: Vec<TokenStream>,
	descriptors: Vec<TokenStream>,
	getters: Vec<TokenStream>,
}

impl Output {
	fn add(
		&mut self,
		owner: &Ident,
		implementation: &Ident,
		message: &Message,
		attr: Option<&Attribute>,
		standalone: bool,
	) {
		let name = last(attr.map_or_else(|| message.type_path(), Attribute::type_path));
		let method = match attr {
			Some(a) => Some(a.method()),
			None => message.value(),
		};
		let index = self.info.len();
		self.info.push(metadata(message.key(), method));
		let fields = message.attributes().filter(|_| attr.is_none()).map(|a| {
			let field = a.field();
			let ty = last(a.type_path());
			let doc = format!("Translation for `.{}`.", a.name());
			quote!(#[doc = #doc] pub #field: super::#ty<'owner>)
		});
		let values = message.attributes().filter(|_| attr.is_none()).map(|a| {
			let field = a.field();
			let ty = last(a.type_path());
			quote!(#field: #ty::new(owner))
		});
		let format = method.map(|method| formatter(method, implementation, standalone));
		let docs = description(message, attr);
		self.views.push(quote! {
			/// Read-only descriptor fields.
			#[derive(::std::clone::Clone, ::std::marker::Copy)]
			pub struct #name<'owner> {
				pub(super) owner: &'owner super::super::#owner,
				/// Static Fluent and Rust metadata for this entry.
				pub info: &'static super::__fluent_codegen::MessageInfo,
				#(#fields,)*
			}
		});
		self.descriptors.push(quote! {
			#[doc = #docs]
			#[derive(::std::clone::Clone, ::std::marker::Copy)]
			pub struct #name<'owner>(__fields::#name<'owner>);

			impl<'owner> #name<'owner> {
				pub(super) fn new(owner: &'owner super::#owner) -> Self {
					Self(__fields::#name { owner, info: &__MESSAGES[#index], #(#values,)* })
				}

				/// Return the catalog instance that provided this descriptor.
				pub fn owner(&self) -> &'owner super::#owner {
					self.0.owner
				}

				#format
			}

			impl<'owner> ::std::ops::Deref for #name<'owner> {
				type Target = __fields::#name<'owner>;

				fn deref(&self) -> &Self::Target {
					&self.0
				}
			}

			impl ::std::fmt::Debug for #name<'_> {
				fn fmt(&self, f:&mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
					let mut debug = f.debug_struct(stringify!(#name));
					debug.field("module", &super::#owner::PATH).field("key", &self.info.key);
					if let ::std::option::Option::Some(attr) = self.info.attribute {
						debug.field("attribute", &attr);
					}
					debug.field("locale", &self.owner().locale()).finish()
				}
			}
		});
	}
}

pub(crate) fn render(module: &Module, implementation: &Ident, standalone: bool) -> TokenStream {
	let owner = last(module.type_path());
	let space = module.accessors().last().unwrap();
	let mut out = Output::default();
	for message in module.messages() {
		let name = last(message.type_path());
		let getter = message.getter();
		let docs = format!("Inspect [`{space}::{name}`] on this catalog.");
		out.getters.push(quote! {
			#[doc = #docs]
			pub fn #getter(&self) -> #space::#name<'_> {
				#space::#name::new(self)
			}
		});
		out.add(owner, implementation, message, None, standalone);
		for attribute in message.attributes() {
			out.add(owner, implementation, message, Some(attribute), standalone);
		}
	}
	let Output {
		info,
		views,
		descriptors,
		getters,
	} = out;
	let docs = format!("Message descriptors for [`{owner}`].");
	let limited = partial::leaf(module);

	quote! {
		impl __PartialScope for #owner {
			type View = #space::__partial::__View;
		}

		impl #owner {
			#(#getters)*
		}

		#[doc = #docs]
		pub mod #space {
			use super::__fluent_codegen;

			pub(super) static __MESSAGES: &[__fluent_codegen::MessageInfo] = &[#(#info,)*];

			/// Implementation of read-only field access.
			#[doc(hidden)]
			pub mod __fields {
				#(#views)*
			}
			#(#descriptors)*

			#limited
		}
	}
}
