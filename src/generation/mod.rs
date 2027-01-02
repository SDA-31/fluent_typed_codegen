mod assembly;
mod check;
pub(crate) mod delivery;
pub(crate) mod entries;
mod export;
pub(crate) mod ftl;
mod history;
pub(crate) mod outcome;
pub(crate) mod parents;
mod patterns;
mod pipeline;
mod rules;
mod rust_file;
pub(crate) mod selection;

pub use check::check;
#[cfg(feature = "cli")]
pub use check::cli_check;
pub use export::export;
pub use outcome::CatalogReport;

pub use pipeline::{
	build, build_with_extension, build_with_options, generate, generate_with_extension, try_build,
	try_build_with_extension, try_build_with_options,
};

#[cfg(test)]
#[path = "tests/generation.rs"]
mod tests;
