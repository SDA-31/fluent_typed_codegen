//! Temporary adapter for fluent-typed 0.11.0. Once upstream exposes fallible
//! typed accessors, delegate to those and remove the private bundle access.
use crate::Method;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Ident, Type};

pub(super) fn body(method: &Method, implementation: &Ident, result: &Type) -> TokenStream {
	let key = method.key();
	let bundle = quote!(super::#implementation::__bundle(self.owner()));
	let args = arguments(method);
	if !method.elements.is_empty() {
		return structured(method, result, bundle, args);
	}

	match method.attribute() {
		Some(name) => quote!(#bundle.attr(#key, #name, #args)),
		None => quote!(#bundle.msg(#key, #args)),
	}
}

fn arguments(method: &Method) -> TokenStream {
	if method.arguments.is_empty() {
		return quote!(::std::option::Option::None);
	}

	let setters = method.arguments.iter().map(|parameter| {
		let name = &parameter.name;
		let value = parameter.value();
		quote!(__args.set(#name, #value);)
	});
	quote!({
		let mut __args = __fluent_codegen::fluent_typed::prelude::FluentArgs::new();
		#(#setters)*
		::std::option::Option::Some(__args)
	})
}

fn structured(
	method: &Method,
	result: &Type,
	bundle: TokenStream,
	args: TokenStream,
) -> TokenStream {
	let key = method.key();
	let vars = method
		.elements
		.iter()
		.filter_map(|(name, term)| (!term).then_some(name));
	let terms = method
		.elements
		.iter()
		.filter_map(|(name, term)| term.then_some(name));
	let count = method.segment_fields.len();
	let segment = quote!(__fluent_codegen::fluent_typed::prelude::Segment);
	let mut patterns = Vec::new();
	let mut fields = Vec::new();
	for (index, name) in method.segment_fields.iter().enumerate() {
		let value = format_ident!("__part_{index}");
		if index % 2 == 0 {
			patterns.push(quote!(#segment::Text(#value)));
		} else if method.elements[index / 2].1 {
			patterns.push(quote!(#segment::Term(#value)));
		} else {
			patterns.push(quote!(#segment::Gap));
			fields.push(quote!(#name: __fluent_codegen::fluent_typed::prelude::ElementGap));
			continue;
		}
		fields.push(quote!(#name: #value));
	}

	// A nested marker can pass validation but resolve to fewer segments.
	// Check both length and kind before constructing the original result type.
	quote! {
		let __segments = #bundle.msg_segments(#key, &[#(#vars),*], &[#(#terms),*], #args)?;
		let ::std::result::Result::Ok([#(#patterns),*]) =
			<[#segment; #count] as ::std::convert::TryFrom<_>>::try_from(__segments)
		else {
			return ::std::result::Result::Err(__fluent_codegen::fluent_typed::L10nError::Format {
				id: ::std::string::String::from(#key),
				attribute: ::std::option::Option::None,
				errors: ::std::vec![::std::string::String::from("resolved Element segments do not match the generated layout")],
			});
		};
		::std::result::Result::Ok(#result { #(#fields),* })
	}
}
