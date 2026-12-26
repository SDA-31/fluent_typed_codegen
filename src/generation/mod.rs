mod assembly;
mod check;
pub(crate) mod entries;
mod export;
pub(crate) mod outcome;
pub(crate) mod selection;
pub use check::check;
pub use export::export;
pub use outcome::CatalogReport;
mod history;
pub(crate) mod parents;
mod patterns;
mod pipeline;
mod rules;

pub use pipeline::{build, build_with, from_cargo, from_cargo_with, generate, generate_with};

#[cfg(test)]
#[path = "tests/generation.rs"]
mod tests;
