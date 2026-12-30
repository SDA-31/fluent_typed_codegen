mod assembly;
mod check;
pub(crate) mod entries;
mod export;
mod history;
pub(crate) mod outcome;
pub(crate) mod parents;
mod patterns;
mod pipeline;
mod rules;
pub(crate) mod selection;

pub use check::check;
#[cfg(feature = "cli")]
pub use check::cli_check;
pub use export::export;
pub use outcome::CatalogReport;

pub use pipeline::{
	build, build_with, build_with_options, from_cargo_with, generate, generate_with, try_build,
	try_build_with_options,
};

#[cfg(test)]
#[path = "tests/generation.rs"]
mod tests;
