//! Attach the source module's path to shared graph diagnostics.
use crate::{
	BuildError,
	schema::{ReferenceError, Schema, validate_references},
};
use std::path::Path;

pub(super) fn validate(schema: &Schema, path: &Path) -> Result<(), BuildError> {
	validate_references(schema).map_err(|error| match error {
		ReferenceError::Undefined { key, target } => BuildError::UndefinedReference {
			path: path.into(),
			key,
			target,
		},
		ReferenceError::Cyclic { key } => BuildError::CyclicReference {
			path: path.into(),
			key,
		},
	})
}
