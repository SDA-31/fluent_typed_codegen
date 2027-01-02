//! Invoke the public upstream generator once per module, without rewriting Fluent.
use crate::{BuildError, IoOperation, UpstreamShapeError, build_io, discovery::CatalogSources};
use fluent_typed::{BuildOptions, FtlOutputOptions, try_build_from_locales_folder};
use std::{
	collections::hash_map::DefaultHasher,
	hash::{Hash, Hasher},
	path::Path,
};

pub(crate) fn input_root(sources: &CatalogSources) -> String {
	// Upstream emits Cargo rerun dependencies on these inputs. Keep them under
	// target instead of deleting them and causing a perpetual rebuild. A changed
	// module/language inventory selects a fresh tree, so removed locales cannot leak.
	let mut topology = DefaultHasher::new();

	for module in &sources.modules {
		(&module.language, &module.path).hash(&mut topology);
	}

	format!("inputs/{:016x}", topology.finish())
}

pub(crate) struct Generated {
	pub rust: String,
	pub scratch: tempfile::TempDir,
}

pub(crate) type Modules = std::collections::BTreeMap<String, Generated>;

pub(super) fn generate(
	sources: &CatalogSources,
	paths: &[String],
	output: &Path,
) -> Result<(Modules, std::collections::BTreeSet<String>), BuildError> {
	let mut writes = std::collections::BTreeSet::new();
	let mut modules = Modules::new();
	let inputs = input_root(sources);

	for path in paths {
		let stem = path.strip_suffix(".ftl").expect("discovered FTL path");
		let module_input = build_io::output_path(output, format!("{inputs}/{stem}"))?;

		for module in sources.modules.iter().filter(|module| &module.path == path) {
			let file = format!("{inputs}/{stem}/{}/module.ftl", module.language);
			if build_io::replace(output, &file, module.text.as_bytes())? {
				writes.insert(file);
			}
		}

		let generated = generate_module(
			path,
			&sources.configuration.source_language,
			&module_input,
			output,
			&sources.options,
		)?;
		modules.insert(path.clone(), generated);
	}

	Ok((modules, writes))
}

/// Recheck a suspected missing method against only its source language.
/// Keep the input directory stable because upstream registers it with Cargo.
/// The .ftl suffix separates a leaf from nested paths across inventory changes.
pub(crate) fn source_contract(
	module_path: &str,
	source_language: &str,
	source: &str,
	output: &Path,
	options: &crate::CatalogBuildOptions,
) -> Result<String, BuildError> {
	let input = build_io::output_path(
		output,
		format!("contract-inputs/{source_language}/{module_path}"),
	)?;
	let directory = build_io::output_path(&input, source_language)?;
	build_io::create_dir_all(&directory)?;
	build_io::write(directory.join("module.ftl"), source)?;

	let generated = generate_module(module_path, source_language, &input, output, options)?;
	Ok(generated.rust)
}

fn generate_module(
	module_path: &str,
	source_language: &str,
	module_input: &Path,
	output: &Path,
	settings: &crate::CatalogBuildOptions,
) -> Result<Generated, BuildError> {
	// Upstream's raw Rust contains its storage policy. Keep this transient
	// version out of the final file even when upstream itself skips equal writes.
	let scratch = tempfile::tempdir_in(output)
		.map_err(|error| BuildError::io(IoOperation::CreateDirectory, output, error))?;
	let raw = scratch.path().join("translations.rs");
	let ftl = scratch.path().join("translations.ftl");
	let options = BuildOptions::default()
		// Keep negotiation explicit instead of relying on host feature unification.
		.with_langneg()
		.with_locales_folder(BuildError::utf8(module_input)?)
		// Upstream's default owns API annotations, not the app's startup language.
		.with_default_language(source_language)
		.with_lint_level(settings.lint_level)
		.with_prefix(&settings.prefix)
		.with_output_file_path(BuildError::utf8(&raw)?)
		.with_ftl_output(FtlOutputOptions::single_file(BuildError::utf8(&ftl)?))
		.without_format();

	let options = if settings.bidi_isolation {
		options
	} else {
		options.without_bidi_isolation()
	};

	try_build_from_locales_folder(options).map_err(|source| BuildError::Upstream {
		module: module_path.to_owned(),
		source: Box::new(source),
	})?;

	Ok(Generated {
		rust: remove_embedded(&raw)?,
		scratch,
	})
}

/// Remove upstream's storage policy while preserving typed message accessors.
/// Reject an unfamiliar generator shape instead of silently shipping FTL payloads.
pub(crate) fn remove_embedded(output: &Path) -> Result<String, BuildError> {
	use syn::{ImplItem, Item, Type, parse_quote};

	let text = build_io::read_to_string(output)?;
	let mut syntax = syn::parse_file(&text).map_err(|source| BuildError::Syntax {
		file: output.into(),
		source,
	})?;
	let mut data = false;
	let mut contracts = false;
	let mut removed = std::collections::BTreeSet::new();
	let mut items = Vec::new();

	for mut item in syntax.items {
		match &mut item {
			Item::Static(value) if value.ident == "LANG_DATA" => {
				if data
					|| !matches!(value.expr.as_ref(), syn::Expr::Macro(value) if value.mac.path.is_ident("include_bytes"))
				{
					return Err(BuildError::UpstreamShape {
						path: output.into(),
						reason: UpstreamShapeError::LangData,
					});
				}

				data = true;
				continue;
			}
			Item::Static(value) if value.ident == "MESSAGE_CONTRACTS" => {
				contracts = matches!(value.vis, syn::Visibility::Public(_));
			}
			Item::Static(value)
				if value.ident != "ALL_LANGS"
					&& !matches!(value.ty.as_ref(), Type::Path(ty) if ty.path.is_ident("LanguageIdentifier")) =>
			{
				return Err(BuildError::UpstreamShape {
					path: output.into(),
					reason: UpstreamShapeError::Static {
						name: value.ident.to_string(),
					},
				});
			}
			Item::Const(value) => {
				return Err(BuildError::UpstreamShape {
					path: output.into(),
					reason: UpstreamShapeError::Constant {
						name: value.ident.to_string(),
					},
				});
			}
			Item::Use(import) if matches!(&import.tree, syn::UseTree::Path(path) if path.ident == "std") =>
			{
				item = parse_quote! {
					use std::{fmt::Display, ops::Deref, slice::Iter, str::FromStr};
				};
			}
			Item::Impl(implementation)
				if implementation.trait_.is_none()
					&& matches!(implementation.self_ty.as_ref(), Type::Path(ty) if ty.path.is_ident("L10n")) =>
			{
				let mut retained = Vec::new();

				for item in std::mem::take(&mut implementation.items) {
					let ImplItem::Fn(function) = &item else {
						return Err(BuildError::UpstreamShape {
							path: output.into(),
							reason: UpstreamShapeError::L10nItem,
						});
					};
					let name = function.sig.ident.to_string();

					match name.as_str() {
						"byte_range" | "load" | "load_all" | "language_name" => {
							removed.insert(name);
						}
						"iter" | "langneg" => retained.push(item),
						_ => {
							return Err(BuildError::UpstreamShape {
								path: output.into(),
								reason: UpstreamShapeError::L10nMethod { name },
							});
						}
					}
				}

				implementation.items = retained;
			}
			_ => {}
		}

		items.push(item);
	}

	if !data
		|| !contracts
		|| !["byte_range", "load", "load_all"]
			.iter()
			.all(|name| removed.contains(*name))
	{
		return Err(BuildError::UpstreamShape {
			path: output.into(),
			reason: UpstreamShapeError::MissingHelpers,
		});
	}

	syntax.items = items;
	Ok(prettyplease::unparse(&syntax))
}
