mod references;
mod runtime;
mod validation;

pub(super) use crate::SchemaError;
pub(super) use references::{ReferenceError, validate_references};
pub(super) use runtime::runtime_source;
pub use validation::{Schema, schema, schema_with_references, validate_explicit};

#[cfg(test)]
pub(super) use validation::validate;

#[cfg(all(test, feature = "build"))]
#[path = "tests/schema.rs"]
mod tests;
