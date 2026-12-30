//! Match declarations, published contracts and actual Fluent calls by FTL identity.
use crate::{
	ArgumentKind as Kind, BuildError,
	catalog_schema::{Method, Parameter},
	schema::Schema,
};
use std::collections::{BTreeMap, BTreeSet};
use syn::{
	Expr, FnArg, ImplItem, Item, Lit, Member, Pat, ReturnType, Type, Visibility, parse_quote,
	visit::{self, Visit},
};

fn invalid(module: &str, key: &str, detail: &str) -> BuildError {
	BuildError::Catalog {
		path: module.into(),
		message: format!("{key}: {detail} (fluent-typed 0.10.1)"),
	}
}

fn text(expr: &Expr) -> Option<String> {
	let Expr::Lit(lit) = expr else { return None };
	let Lit::Str(value) = &lit.lit else {
		return None;
	};
	Some(value.value())
}

fn field<'a>(expr: &'a Expr, name: &str) -> Option<&'a Expr> {
	let Expr::Struct(value) = expr else {
		return None;
	};
	value.fields.iter().find_map(|field| match &field.member {
		Member::Named(id) if id == name => Some(&field.expr),
		_ => None,
	})
}

fn array(expr: &Expr) -> Option<&syn::ExprArray> {
	let Expr::Reference(reference) = expr else {
		return None;
	};
	let Expr::Array(values) = &*reference.expr else {
		return None;
	};
	Some(values)
}

fn strings(expr: &Expr) -> Option<Vec<String>> {
	array(expr)?.elems.iter().map(text).collect()
}

struct Contract {
	key: String,
	attribute: Option<String>,
	vars: Vec<String>,
	bools: Vec<String>,
	elements: Vec<(String, bool)>,
}

impl Contract {
	fn parse(entry: &Expr) -> Option<Self> {
		let key = text(field(entry, "message")?)?;
		let attribute = match field(entry, "attribute")? {
			Expr::Path(path) if path.path.is_ident("None") => None,
			Expr::Call(call)
				if matches!(&*call.func,Expr::Path(p) if p.path.is_ident("Some"))
					&& call.args.len() == 1 =>
			{
				Some(text(&call.args[0])?)
			}
			_ => return None,
		};
		let vars = strings(field(entry, "vars")?)?;
		let bools = strings(field(entry, "bool_vars")?)?;
		let mut elements = Vec::new();
		for marker in &array(field(entry, "elements")?)?.elems {
			let name = text(field(marker, "name")?)?;
			let Expr::Lit(lit) = field(marker, "is_term")? else {
				return None;
			};
			let Lit::Bool(is_term) = &lit.lit else {
				return None;
			};
			elements.push((name, is_term.value));
		}

		Some(Self {
			key,
			attribute,
			vars,
			bools,
			elements,
		})
	}

	fn id(&self) -> String {
		self.attribute.as_ref().map_or_else(
			|| self.key.clone(),
			|attribute| format!("{}.{attribute}", self.key),
		)
	}
}

#[derive(Default)]
struct Calls<'a> {
	fluent: Vec<&'a syn::ExprMethodCall>,
	arguments: Vec<&'a syn::ExprMethodCall>,
}

impl<'a> Visit<'a> for Calls<'a> {
	fn visit_expr_method_call(&mut self, call: &'a syn::ExprMethodCall) {
		if *call.receiver == parse_quote!(self.0) {
			self.fluent.push(call);
		} else if call.method == "set" && *call.receiver == parse_quote!(_args) {
			self.arguments.push(call);
		}

		visit::visit_expr_method_call(self, call);
	}
}

fn target(call: &syn::ExprMethodCall) -> Option<String> {
	let key = text(call.args.first()?)?;
	match (call.method.to_string().as_str(), call.args.len()) {
		("msg", 2) | ("msg_segments", 4) => Some(key),
		("attr", 3) => Some(format!("{key}.{}", text(&call.args[1])?)),
		_ => None,
	}
}

fn parameters(
	function: &syn::Signature,
	calls: &Calls<'_>,
	contract: &Contract,
) -> Option<Vec<Parameter>> {
	if function.inputs.len() != 1 + contract.vars.len()
		|| calls.arguments.len() != contract.vars.len()
		|| function.inputs.first() != Some(&parse_quote!(&self))
	{
		return None;
	}

	let mut parameters = Vec::new();
	let mut bools = Vec::new();
	let mut generics = function.generics.type_params();
	for (index, (name, call)) in contract.vars.iter().zip(&calls.arguments).enumerate() {
		let FnArg::Typed(parameter) = &function.inputs[index + 1] else {
			return None;
		};
		let Pat::Ident(pat) = &*parameter.pat else {
			return None;
		};
		let id = &pat.ident;
		if call.args.len() != 2 || text(&call.args[0])? != *name {
			return None;
		}
		let kind = if *parameter.ty == parse_quote!(bool) {
			bools.push(name.clone());
			Kind::Boolean
		} else {
			let generic = generics.next()?;
			let ty = &generic.ident;
			if *parameter.ty != parse_quote!(#ty) || generic.bounds.len() != 1 {
				return None;
			}
			let bound = &generic.bounds[0];
			if *bound == parse_quote!(AsRef<str>) {
				Kind::String
			} else if *bound == parse_quote!(Into<FluentNumber>) {
				Kind::Number
			} else if *bound == parse_quote!(Into<FluentValue<'a>>) {
				Kind::Value
			} else {
				return None;
			}
		};
		let parameter = Parameter {
			name: name.clone(),
			parameter: id.clone(),
			kind,
		};
		if call.args[1] != parameter.value() {
			return None;
		}
		parameters.push(parameter);
	}

	if generics.next().is_some() || bools != contract.bools {
		return None;
	}
	let expected: Expr = if parameters.is_empty() {
		parse_quote!(None)
	} else {
		parse_quote!(Some(_args))
	};
	(calls.fluent[0].args.last()? == &expected).then_some(parameters)
}

fn result_type(
	syntax: &syn::File,
	function: &syn::Signature,
	call: &syn::ExprMethodCall,
	contract: &Contract,
) -> Option<(Type, Vec<syn::Ident>)> {
	let ReturnType::Type(_, ty) = &function.output else {
		return None;
	};
	if contract.elements.is_empty() {
		return (call.method != "msg_segments" && **ty == parse_quote!(String))
			.then(|| ((**ty).clone(), Vec::new()));
	}
	if call.method != "msg_segments" {
		return None;
	}
	for (index, term) in [(1, false), (2, true)] {
		let expected = contract
			.elements
			.iter()
			.filter_map(|(name, is_term)| (*is_term == term).then_some(name.clone()))
			.collect::<Vec<_>>();
		if strings(&call.args[index])? != expected {
			return None;
		}
	}
	let Type::Path(path) = ty.as_ref() else {
		return None;
	};
	// Keep the upstream field names, including any disambiguation of repeated markers.
	let fields = syntax.items.iter().find_map(|item| match item {
		Item::Struct(s)
			if matches!(s.vis, Visibility::Public(_)) && path.path.is_ident(&s.ident) =>
		{
			Some(&s.fields)
		}
		_ => None,
	})?;
	if fields.len() != 2 * contract.elements.len() + 1 {
		return None;
	}

	let mut names = Vec::new();
	for (index, field) in fields.iter().enumerate() {
		let expected: Type = if index % 2 == 1 && !contract.elements[index / 2].1 {
			parse_quote!(ElementGap)
		} else {
			parse_quote!(String)
		};
		if !matches!(field.vis, Visibility::Public(_)) || field.ty != expected {
			return None;
		}
		names.push(field.ident.clone()?);
	}
	Some(((**ty).clone(), names))
}

pub(crate) fn methods(
	module: &str,
	schema: &Schema,
	syntax: &syn::File,
) -> Result<BTreeMap<String, Method>, BuildError> {
	let mut contracts = BTreeMap::new();
	let mut tables = syntax.items.iter().filter_map(|item| match item {
		Item::Static(s) if s.ident == "MESSAGE_CONTRACTS" => array(&s.expr),
		_ => None,
	});
	let Some(table) = tables.next().filter(|_| tables.next().is_none()) else {
		return Err(invalid(module, "MESSAGE_CONTRACTS", "expected one array"));
	};
	for entry in &table.elems {
		let contract = Contract::parse(entry)
			.ok_or_else(|| invalid(module, "MESSAGE_CONTRACTS", "unexpected record"))?;
		let key = contract.id();
		if contracts.insert(key.clone(), contract).is_some() {
			return Err(invalid(module, &key, "duplicate contract"));
		}
	}

	let mut methods = BTreeMap::new();
	let mut names = BTreeSet::new();
	for item in &syntax.items {
		let Item::Impl(block) = item else { continue };
		if block.trait_.is_some()
			|| !matches!(&*block.self_ty, Type::Path(ty) if ty.path.is_ident("L10nLanguage"))
		{
			continue;
		}
		for item in &block.items {
			let ImplItem::Fn(method) = item else { continue };
			let signature = &method.sig;
			let name = signature.ident.to_string();
			if !matches!(method.vis, Visibility::Public(_))
				|| matches!(name.as_str(), "new" | "new_external")
			{
				continue;
			}
			let mut calls = Calls::default();
			calls.visit_block(&method.block);
			let [call] = calls.fluent.as_slice() else {
				return Err(invalid(module, &name, "expected one Fluent call"));
			};
			let key =
				target(call).ok_or_else(|| invalid(module, &name, "unexpected Fluent call"))?;
			if methods.contains_key(&key) || !names.insert(name) {
				return Err(invalid(module, &key, "duplicate accessor"));
			}

			let contract = contracts
				.get(&key)
				.ok_or_else(|| invalid(module, &key, "missing method contract"))?;
			let arguments = parameters(signature, &calls, contract).ok_or_else(|| {
				invalid(module, &key, "unexpected argument signature or conversion")
			})?;
			let (result, segment_fields) = result_type(syntax, signature, call, contract)
				.ok_or_else(|| invalid(module, &key, "unexpected result or Element markers"))?;
			methods.insert(
				key,
				Method {
					key: contract.key.clone(),
					attribute: contract.attribute.clone(),
					signature: signature.clone(),
					arguments,
					result,
					segment_fields,
					elements: contract.elements.clone(),
				},
			);
		}
	}

	for key in schema.keys().filter(|key| !key.starts_with('-')) {
		if !methods.contains_key(key) {
			return Err(invalid(module, key, "missing typed accessor"));
		}
	}
	for key in contracts.keys() {
		if !schema.contains_key(key) || key.starts_with('-') || !methods.contains_key(key) {
			return Err(invalid(module, key, "unmatched method contract"));
		}
	}
	Ok(methods)
}
