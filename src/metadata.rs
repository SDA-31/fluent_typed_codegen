//! Compile filesystem input locations and catalog settings into Rust constants.
use crate::{BuildError, Settings, discovery::CatalogSources};
use proc_macro2::TokenStream;
use quote::quote;
use std::path::Path;

pub(super) fn render(
	settings: &Settings,
	sources: &CatalogSources,
	config_path: &Path,
) -> Result<TokenStream, BuildError> {
	let catalog = BuildError::utf8(&settings.manifest)?;
	let default_language = &sources.configuration.default_language;
	let source_language = &sources.configuration.source_language;
	let translations_directory = BuildError::utf8(&sources.configuration.translations_directory)?;
	let configuration = if sources.options.output_file_path.is_some() {
		quote!(::std::concat!(::std::env!("CARGO_MANIFEST_DIR"), "/", #catalog))
	} else {
		let path = BuildError::utf8(config_path)?;
		quote!(#path)
	};
	let mut modules = Vec::new();

	for module in &sources.modules {
		let language = &module.language;
		let path = &module.path;
		modules.push(quote!((#language, #path)));
	}

	Ok(quote! {
		/// Build-time TOML path relative to the consuming Cargo package.
		/// Runtime filesystem locations and engine asset addresses are application-owned.
		pub const MANIFEST_PATH: &str = #catalog;
		/// Language tag of `Locale::default()` at build time.
		pub const DEFAULT_LANGUAGE: &str = #default_language;
		/// Language whose messages and type annotations define the generated API.
		pub const SOURCE_LANGUAGE: &str = #source_language;
		/// Required `translations-directory` relative to the folder containing the TOML file.
		pub const TRANSLATIONS_DIRECTORY: &str = #translations_directory;
		/// Unmodified definition text embedded at build time.
		pub const MANIFEST_CONFIG: &str = include_str!(#configuration);
		/// Known modules as (locale code, logical path below that locale), without FTL data.
		/// Module paths are logical addresses, independent of the runtime storage format.
		pub const MODULES: &[(&str, &str)] = &[#(#modules,)*];
	})
}
