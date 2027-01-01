pub(crate) mod arguments;
mod partial;
mod references;
mod runtime;
mod validation;

pub(super) use crate::SchemaError;
#[cfg(feature = "build")]
pub(super) use references::{ReferenceError, validate_references};
pub use runtime::{accept_module, validate_module};
pub(super) use validation::Schema;
#[cfg(feature = "build")]
pub(super) use validation::{schema, schema_with_references, validate_explicit};

#[cfg(all(test, feature = "build"))]
pub(super) use validation::validate;

#[cfg(all(test, feature = "build"))]
#[path = "tests/schema.rs"]
mod tests;
