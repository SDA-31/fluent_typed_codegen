mod references;
mod runtime;
mod validation;

pub(super) use crate::SchemaError;
pub(super) use references::{ReferenceError, validate_references};
pub(super) use runtime::runtime_source;
pub use validation::{Schema, schema, schema_with_references, validate, validate_explicit};

#[cfg(all(test, feature = "build"))]
#[path = "tests/schema.rs"]
mod tests;
