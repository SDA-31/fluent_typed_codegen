//! Structured configuration, source and host-generation errors.
#[cfg(feature = "build")]
mod build;
mod config;
#[cfg(feature = "runtime")]
mod format;
mod manifest;
#[cfg(feature = "runtime")]
mod module;
#[cfg(feature = "runtime")]
mod schema;

#[cfg(feature = "build")]
pub use build::{
	BuildError, IoOperation, ModuleMismatch, NameError, NameOwner, SyntaxNode, UpstreamShapeError,
};
pub use config::{ConfigError, ConfigField, FieldError, PathError};
#[cfg(feature = "runtime")]
pub use format::{ExcludedMessage, Exclusion, FormatError, PartialReport};
pub use manifest::ManifestError;
#[cfg(feature = "runtime")]
pub use module::ModuleLoadError;
#[cfg(feature = "runtime")]
pub use schema::{SchemaError, SchemaMismatch, UnexpectedReference};
