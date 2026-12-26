//! Fluent schema validation failures shared by host and generated runtime.
use fluent_syntax::parser::ParserError;
use std::{error::Error, fmt};

/// Fluent syntax, declaration, local reference or public contract error.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SchemaError {
	/// Original parser failures with source byte ranges.
	Parse(Vec<ParserError>),
	/// A message, term or attribute occurs more than once.
	DuplicateKey(String),
	/// A message and a term share the same Fluent bundle identifier.
	NameCollision(String),
	/// A referenced value or attribute has no definition in this module.
	UndefinedReference {
		/// Key containing the reference.
		key: String,
		/// Exact value or attribute required by the reference.
		target: String,
	},
	/// A chain of references returns to a value or attribute already on its path.
	CyclicReference {
		/// Repeated key on the active path.
		key: String,
	},
	/// Public keys or referenced identifiers differ from the source contract.
	ChangedKeys(Vec<String>),
}

impl fmt::Display for SchemaError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Parse(errors) => write!(f, "{errors:?}"),
			Self::DuplicateKey(key) => write!(f, "duplicate Fluent key: {key}"),
			Self::NameCollision(name) => write!(
				f,
				"Fluent message `{name}` and term `-{name}` share an identifier"
			),
			Self::UndefinedReference { key, target } => write!(
				f,
				"`{key}` references `{target}`, which is not defined in this FTL module"
			),
			Self::CyclicReference { key } => write!(f, "cyclic Fluent reference involving `{key}`"),
			Self::ChangedKeys(keys) => write!(
				f,
				"Fluent keys/references changed; rebuild required: {keys:?}"
			),
		}
	}
}

impl Error for SchemaError {
	fn source(&self) -> Option<&(dyn Error + 'static)> {
		match self {
			Self::Parse(errors) => errors.first().map(|error| error as &(dyn Error + 'static)),
			_ => None,
		}
	}
}
