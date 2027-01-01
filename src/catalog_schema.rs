//! A checked view of one generation, shared by both generated roots.
use crate::{
	BuildError, CatalogConfig, Decision, Scope,
	discovery::CatalogSources,
	message_types::{self, MessageTypes},
	tree::{Node, names},
	upstream::Modules,
};
use quote::format_ident;
use std::{collections::BTreeMap, path::PathBuf};
use syn::{Ident, Path, Signature, Type, parse_quote};

/// Original declaration, before inheritance or translation rules are applied.
pub struct Definition {
	/// Locale of the declaring file.
	pub locale: String,
	/// Relative FTL module name.
	pub module: String,
	/// Message or term identifier, including the leading dash of a term.
	pub key: String,
	/// Original file.
	pub path: PathBuf,
	/// One-based declaration line.
	pub line: usize,
	/// Names of declared attributes.
	pub attributes: Vec<String>,
	/// Location of the translation rule, if present.
	pub rule_line: Option<usize>,
}

/// Prepared results borrowed for the duration of an extension hook.
pub struct CatalogSchema<'a> {
	sources: &'a CatalogSources,
	scopes: Vec<Scope>,
	pub(crate) modules: BTreeMap<String, Module>,
}

impl<'a> CatalogSchema<'a> {
	pub(crate) fn prepare(
		sources: &'a mut CatalogSources,
		tree: &Node,
		generated: &Modules,
		types: &MessageTypes,
	) -> Result<Self, BuildError> {
		validate_names(sources)?;
		let mut scopes = Vec::new();
		crate::render::collect_scopes(tree, &[], &[], &mut scopes);
		let mut modules = BTreeMap::new();
		for scope in &scopes {
			let Some(path) = &scope.module_path else {
				continue;
			};
			let syntax =
				syn::parse_file(&generated[path].rust).map_err(|source| BuildError::Syntax {
					file: path.into(),
					source,
				})?;
			let methods =
				message_types::methods(path, &sources.schemas[&scope.logical_path], &syntax)?;
			let module = Module::new(scope, methods, types, &sources.options.descriptor_prefix)?;
			module.check_methods()?;
			modules.insert(scope.logical_path.clone(), module);
		}
		crate::generation::delivery::prepare(sources, &modules)?;

		Ok(Self {
			sources,
			scopes,
			modules,
		})
	}

	pub(crate) fn sources(&self) -> &CatalogSources {
		self.sources
	}

	/// Effective configuration after applying the build overrides.
	pub fn config(&self) -> &CatalogConfig {
		&self.sources.configuration
	}

	/// Paths of the root, groups and leaves in declaration order.
	pub fn scopes(&self) -> &[Scope] {
		&self.scopes
	}

	/// Leaves ordered by logical module path.
	pub fn modules(&self) -> impl ExactSizeIterator<Item = &Module> {
		self.modules.values()
	}

	/// All compiled tags with their immediate parents, if any.
	pub fn parents(&self) -> &BTreeMap<String, Option<String>> {
		&self.sources.parents
	}

	/// Original source locations, including terms.
	pub fn definitions(&self) -> &[Definition] {
		&self.sources.definitions
	}

	/// Where the text selected for each locale came from.
	pub fn origins(&self) -> &[Decision] {
		&self.sources.report.rows
	}

	/// Complete FTL for a locale and relative path, including inherited text.
	pub fn bytes(&self, locale: &str, path: &str) -> Option<&[u8]> {
		let modules = &self.sources.modules;
		let index = modules
			.binary_search_by_key(&(locale, path), |m| (m.language.as_str(), m.path.as_str()))
			.ok()?;
		Some(modules[index].text.as_bytes())
	}
}

/// One logical FTL file, regardless of the number of translations.
pub struct Module {
	scope: Scope,
	messages: BTreeMap<String, Message>,
}

/// One source message. A message may have only attributes.
pub struct Message {
	key: String,
	getter: Ident,
	type_path: Path,
	value: Option<Method>,
	attributes: Vec<Attribute>,
}

/// An attribute with its descriptor field and flat Fluent accessor.
pub struct Attribute {
	name: String,
	field: Ident,
	type_path: Path,
	method: Method,
}

/// A verified generated Fluent accessor.
pub struct Method {
	pub(crate) key: String,
	pub(crate) attribute: Option<String>,
	pub(crate) signature: Signature,
	pub(crate) result: Type,
	pub(crate) arguments: Vec<Parameter>,
	pub(crate) elements: Vec<(String, bool)>,
	pub(crate) segment_fields: Vec<Ident>,
}

pub(crate) struct Parameter {
	pub name: String,
	pub parameter: Ident,
	pub kind: Kind,
}

use crate::ArgumentKind as Kind;

impl Parameter {
	// Use the same conversion when verifying the upstream accessor and emitting try_format.
	pub(crate) fn value(&self) -> syn::Expr {
		let id = &self.parameter;
		match self.kind {
			Kind::String => parse_quote!(#id.as_ref()),
			Kind::Number | Kind::Value => parse_quote!(#id.into()),
			Kind::Boolean => parse_quote!(if #id { "true" } else { "false" }),
		}
	}
}

fn parts(name: &str) -> Result<(String, String), BuildError> {
	match name {
		"self" | "Self" => Ok(("_self".into(), "SelfMessage".into())),
		"crate" => Ok(("_crate".into(), "Crate".into())),
		"super" => Ok(("_super".into(), "Super".into())),
		_ => names(name),
	}
}

fn descriptor_path(scope: &Scope, name: &str) -> Path {
	let space = &scope.accessors;
	let ty = format_ident!("{name}");
	parse_quote!(#(#space::)* #ty)
}

impl Module {
	fn new(
		scope: &Scope,
		methods: BTreeMap<String, Method>,
		types: &MessageTypes,
		prefix: &str,
	) -> Result<Self, BuildError> {
		let mut messages = BTreeMap::new();
		for (_, mut method) in methods {
			if !method.elements.is_empty() {
				let Type::Path(ty) = &method.result else {
					unreachable!()
				};
				let alias = types[&scope.logical_path]
					.iter()
					.find(|t| ty.path.is_ident(&t.original))
					.ok_or_else(|| BuildError::Catalog {
						path: scope.module_path.clone().unwrap().into(),
						message: format!("{}: missing public result type", method.key),
					})?;
				let mut public = scope.type_path.clone();
				public.segments.last_mut().unwrap().ident = alias.alias.clone();
				method.result = parse_quote!(#public);
				method.signature.output = parse_quote!(-> #public);
			}

			let key = &method.key;
			let (name, ty) = parts(key)?;
			let getter =
				crate::tree::escaped(&format!("{prefix}{}", name.trim_start_matches("r#")))?;
			let message = messages.entry(key.clone()).or_insert_with(|| Message {
				key: key.clone(),
				getter,
				type_path: descriptor_path(scope, &ty),
				value: None,
				attributes: Vec::new(),
			});

			if let Some(name) = method.attribute.clone() {
				let (field, suffix) = parts(&name)?;
				let field = match field.as_str() {
					"owner" | "format" | "try_format" | "info" => format_ident!("_{field}"),
					_ => crate::tree::escaped(&field)?,
				};
				message.attributes.push(Attribute {
					name,
					field,
					type_path: descriptor_path(scope, &format!("{ty}{suffix}")),
					method,
				});
			} else {
				message.value = Some(method);
			}
		}

		Ok(Self {
			scope: scope.clone(),
			messages,
		})
	}

	/// Relative FTL filename, including the extension.
	pub fn path(&self) -> &str {
		self.scope.module_path.as_deref().unwrap()
	}

	/// Public type path relative to the generated root.
	pub fn type_path(&self) -> &Path {
		&self.scope.type_path
	}

	/// Accessors from the root to this module.
	pub fn accessors(&self) -> &[Ident] {
		&self.scope.accessors
	}

	/// Messages in FTL key order.
	pub fn messages(&self) -> impl ExactSizeIterator<Item = &Message> {
		self.messages.values()
	}

	/// All callable values and attributes, without duplicating their descriptions.
	pub fn methods(&self) -> impl Iterator<Item = &Method> {
		self.messages().flat_map(|message| {
			message
				.value
				.iter()
				.chain(message.attributes().map(Attribute::method))
		})
	}
}

impl Message {
	/// Original FTL identifier.
	pub fn key(&self) -> &str {
		&self.key
	}

	/// Method returning the descriptor on the owning module.
	pub fn getter(&self) -> &Ident {
		&self.getter
	}

	/// Descriptor type relative to the root.
	pub fn type_path(&self) -> &Path {
		&self.type_path
	}

	/// Direct accessor for the value, if the message has one.
	pub fn value(&self) -> Option<&Method> {
		self.value.as_ref()
	}

	/// Attributes in original name order.
	pub fn attributes(&self) -> impl ExactSizeIterator<Item = &Attribute> {
		self.attributes.iter()
	}
}

impl Attribute {
	/// FTL attribute name without a leading dot.
	pub fn name(&self) -> &str {
		&self.name
	}

	/// Escaped Rust field name.
	pub fn field(&self) -> &Ident {
		&self.field
	}

	/// Descriptor type relative to the root.
	pub fn type_path(&self) -> &Path {
		&self.type_path
	}

	/// The same accessor returned by [`Module::methods`].
	pub fn method(&self) -> &Method {
		&self.method
	}
}

impl Method {
	/// Original FTL key.
	pub fn key(&self) -> &str {
		&self.key
	}

	/// Attribute name, or `None` for a message value.
	pub fn attribute(&self) -> Option<&str> {
		self.attribute.as_deref()
	}

	/// Identifier of the direct Rust call.
	pub fn ident(&self) -> &Ident {
		&self.signature.ident
	}

	/// Typed call including receiver, generics and result.
	pub fn signature(&self) -> &Signature {
		&self.signature
	}

	/// Result using the public alias for a structured message.
	pub fn result(&self) -> &Type {
		&self.result
	}

	/// FTL variables in call order and the corresponding Rust identifiers.
	pub fn arguments(&self) -> impl ExactSizeIterator<Item = (&str, &Ident, Kind)> {
		self.arguments
			.iter()
			.map(|a| (a.name.as_str(), &a.parameter, a.kind))
	}
}

impl CatalogSchema<'_> {
	pub(crate) fn validate_items(&self, items: &[syn::Item]) -> Result<(), BuildError> {
		let path = |p: &Path| {
			p.segments
				.iter()
				.map(|s| s.ident.to_string().trim_start_matches("r#").to_owned())
				.filter(|s| s != "self")
				.collect::<Vec<_>>()
		};
		for item in items {
			let syn::Item::Impl(block) = item else {
				continue;
			};
			let Type::Path(target) = &*block.self_ty else {
				continue;
			};
			if block.trait_.is_some() {
				continue;
			}
			let target_path = path(&target.path);
			if target_path.len() > 1 {
				for module in self
					.modules()
					.filter(|m| m.accessors().len() + 1 == target_path.len())
				{
					for message in module.messages() {
						let same = |p: &Path| path(p) == target_path;
						if !same(message.type_path())
							&& !message.attributes().any(|a| same(a.type_path()))
						{
							continue;
						}
						for method in &block.items {
							if let syn::ImplItem::Fn(function) = method {
								let name = function.sig.ident.to_string();
								if matches!(
									name.trim_start_matches("r#"),
									"owner" | "new" | "format" | "try_format"
								) {
									return Err(BuildError::Catalog {
										path: module.path().into(),
										message: format!(
											"{}: extension duplicates method {name}",
											message.key()
										),
									});
								}
							}
						}
					}
				}
			}
			let Some(module) = self
				.modules()
				.find(|m| path(m.type_path()) == path(&target.path))
			else {
				continue;
			};
			for item in &block.items {
				let syn::ImplItem::Fn(function) = item else {
					continue;
				};
				let name = function.sig.ident.to_string();
				let name = name.trim_start_matches("r#");
				let same = |id: &Ident| id.to_string().trim_start_matches("r#") == name;
				let existing = module
					.methods()
					.find(|method| same(method.ident()))
					.map(|m| m.key())
					.or_else(|| {
						module
							.messages()
							.find(|m| same(m.getter()))
							.map(|m| m.key())
					});
				if let Some(key) =
					existing.or_else(|| LEAF_METHODS.contains(&name).then_some("catalog"))
				{
					return Err(BuildError::Catalog {
						path: module.path().into(),
						message: format!("{key}: extension duplicates method {name}"),
					});
				}
			}
		}

		Ok(())
	}
}

const LEAF_METHODS: &[&str] = &[
	"new",
	"new_unchecked",
	"new_external",
	"locale",
	"validate",
	"from_manifest",
	"__validate_for_locale",
	"__from_buffers",
	"__external",
	"__validate",
];

/// Check additional descriptor names after retaining upstream collision diagnostics.
fn validate_names(sources: &CatalogSources) -> Result<(), BuildError> {
	let mut declarations = BTreeMap::new();
	for item in &sources.definitions {
		if item.locale == sources.configuration.source_language && !item.key.starts_with('-') {
			declarations
				.entry(&item.module)
				.or_insert_with(Vec::new)
				.push(item);
		}
	}

	for (module, items) in declarations {
		let space = module
			.trim_end_matches(".ftl")
			.split('/')
			.map(|stem| names(stem).map(|n| n.0))
			.collect::<Result<Vec<_>, _>>()?
			.join("::");
		let mut seen = BTreeMap::new();
		for item in items {
			let (_, ty) = parts(&item.key)?;
			let mut insert = |name: String, suffix: &str| {
				let location = format!(
					"{}{} ({}:{})",
					item.key,
					suffix,
					item.path.display(),
					item.line
				);
				if let Some(previous) = seen.insert(name.clone(), location.clone()) {
					return Err(BuildError::Catalog {
						path: item.path.clone(),
						message: format!(
							"{space}::{name} conflicts between {previous} and {location}"
						),
					});
				}
				Ok(())
			};
			insert(ty.clone(), "")?;
			for attr in &item.attributes {
				let (_, attr_ty) = parts(attr)?;
				insert(format!("{ty}{attr_ty}"), &format!(".{attr}"))?;
			}
		}
	}
	Ok(())
}

impl Module {
	fn check_methods(&self) -> Result<(), BuildError> {
		let mut names = BTreeMap::new();
		let mut reserve = |ident: &Ident, key: &str| {
			let name = ident.to_string();
			let name = name.trim_start_matches("r#");
			let previous = if LEAF_METHODS.contains(&name) {
				Some("catalog API".to_owned())
			} else {
				names.insert(name.to_owned(), key.to_owned())
			};
			if let Some(previous) = previous {
				return Err(BuildError::Catalog {
					path: self.path().into(),
					message: format!("{key}: method {name} conflicts with {previous}"),
				});
			}
			Ok(())
		};
		for method in self.methods() {
			reserve(method.ident(), method.key())?;
		}
		for msg in self.messages() {
			reserve(msg.getter(), msg.key())?;
			let mut fields = BTreeMap::new();
			for attr in msg.attributes() {
				if let Some(first) = fields.insert(attr.field(), attr.name()) {
					return Err(BuildError::Catalog {
						path: self.path().into(),
						message: format!(
							"{}: field {} conflicts between .{first} and .{}",
							msg.key(),
							attr.field(),
							attr.name()
						),
					});
				}
			}
		}
		Ok(())
	}
}
