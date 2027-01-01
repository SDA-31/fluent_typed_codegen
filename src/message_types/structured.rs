//! Detect an accessor dropped during cross-locale analysis. The upstream
//! generator alone decides which source messages promise structured results.
use crate::{BuildError, SchemaError, UpstreamShapeError, discovery::CatalogSources, upstream};
use fluent_syntax::{ast, parser};
use std::{collections::BTreeSet, path::Path};
use syn::{Expr, Item, Lit, Member};

pub(crate) fn verify_structured(
	sources: &CatalogSources,
	generated: &upstream::Modules,
	output: &Path,
) -> Result<(), BuildError> {
	let locale = &sources.configuration.source_language;

	for module in sources
		.modules
		.iter()
		.filter(|module| &module.language == locale)
	{
		let source = module.text.as_str();

		if !source.contains("Element") {
			continue;
		}

		let stem = module
			.path
			.strip_suffix(".ftl")
			.expect("discovered FTL path");
		let rust = output.join("modules").join(stem).join("translations.rs");
		let emitted = structured_messages(&rust, &generated[&module.path].rust)?;
		let resource = parser::parse(source).map_err(|(_, errors)| BuildError::Schema {
			path: module.absolute.clone(),
			locale: locale.clone(),
			source: SchemaError::Parse(errors),
		})?;

		// A comment is only a hint to run the source-only comparison. Prose,
		// terms and unsupported indirect arguments never imply a contract.
		let suspect = resource.body.iter().any(|entry| {
			let ast::Entry::Message(message) = entry else {
				return false;
			};

			message.value.is_some()
				&& !emitted.contains(message.id.name)
				&& message.comment.as_ref().is_some_and(|comment| {
					comment.content.iter().any(|line| {
						line.trim_start().starts_with(['$', '-']) && line.contains("Element")
					})
				})
		});

		if !suspect {
			continue;
		}

		let original =
			upstream::source_contract(&module.path, locale, source, output, &sources.options)?;
		let promised = structured_messages(&module.absolute, &original)?;

		if let Some(message) = promised.difference(&emitted).next() {
			return Err(BuildError::MissingStructuredMessage {
				module: module.path.clone(),
				message: message.clone(),
			});
		}
	}

	Ok(())
}

/// Inspect the same per-accessor contracts used by validate_ftl. Never infer
/// an FTL id by reversing Rust naming, escaping or collision rules.
fn structured_messages(path: &Path, rust: &str) -> Result<BTreeSet<String>, BuildError> {
	let syntax = syn::parse_file(rust).map_err(|source| BuildError::Syntax {
		file: path.into(),
		source,
	})?;

	let contracts = syntax.items.iter().find_map(|item| match item {
		Item::Static(item) if item.ident == "MESSAGE_CONTRACTS" => Some(item.expr.as_ref()),
		_ => None,
	});

	contracts
		.and_then(structured_ids)
		.ok_or_else(|| BuildError::UpstreamShape {
			path: path.into(),
			reason: UpstreamShapeError::MissingHelpers,
		})
}

fn structured_ids(contracts: &Expr) -> Option<BTreeSet<String>> {
	let mut ids = BTreeSet::new();

	for entry in &array(contracts)?.elems {
		let Expr::Struct(entry) = entry else {
			return None;
		};

		let field = |name: &str| {
			entry.fields.iter().find_map(|field| match &field.member {
				Member::Named(ident) if ident == name => Some(&field.expr),
				_ => None,
			})
		};

		if array(field("elements")?)?.elems.is_empty() {
			continue;
		}

		let Expr::Lit(lit) = field("message")? else {
			return None;
		};
		let Lit::Str(id) = &lit.lit else {
			return None;
		};

		ids.insert(id.value());
	}

	Some(ids)
}

fn array(expression: &Expr) -> Option<&syn::ExprArray> {
	let Expr::Reference(reference) = expression else {
		return None;
	};
	let Expr::Array(array) = reference.expr.as_ref() else {
		return None;
	};

	Some(array)
}
