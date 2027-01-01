//! Fluent schema validation failures shared by host and generated runtime.
use fluent_syntax::parser::ParserError;
use std::{error::Error, fmt, ops::Range};

/// One unexpected direct reference in the bytes supplied by the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnexpectedReference {
	/// Fluent spelling, including the dollar sign for a variable.
	pub reference: String,
	/// Half-open UTF-8 byte range of the original token.
	pub range: Range<usize>,
	/// One-based line number in the supplied module.
	pub line: usize,
	/// One-based Unicode scalar column.
	pub column: usize,
}

/// A public contract mismatch in one message value or attribute.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemaMismatch {
	/// Message key, including the attribute after a dot when present.
	pub key: String,
	/// Information shared with the descriptor, absent for an unknown key.
	pub info: Option<&'static crate::MessageInfo>,
	/// Missing direct references. Missing declarations have no position.
	pub missing: Vec<String>,
	/// Unexpected references in source order.
	pub unexpected: Vec<UnexpectedReference>,
	/// Whether the declaration itself is missing.
	pub missing_key: bool,
}

/// Fluent syntax, declaration, local reference or public contract error.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SchemaError {
	/// An explicit delivery annotation conflicts with the compiled arguments.
	Argument {
		/// One-based line of the attached comment.
		line: usize,
		/// Original argument, expected type and supplied type or duplicate.
		problem: String,
	},
	/// Original parser failures with source byte ranges.
	Parse(Vec<ParserError>),
	/// The protected Fluent parser rejected a potentially deeply nested file.
	GuardedParse(Vec<String>),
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
	/// Checked byte loading found discrepancies with generated public messages.
	Mismatches(Vec<SchemaMismatch>),
}

impl fmt::Display for SchemaError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Argument { line, problem } => write!(f, "line {line}: {problem}"),
			Self::Parse(errors) => write!(f, "{errors:?}"),
			Self::GuardedParse(errors) => write!(f, "{}", errors.join(", ")),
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
			Self::Mismatches(changes) => {
				f.write_str("Fluent keys/references changed")?;
				for change in changes {
					write!(f, "\n  {}", change.key)?;
					if change.missing_key {
						f.write_str(": missing key")?;
					} else if change.info.is_none() {
						f.write_str(": unexpected key")?;
					}

					for expected in &change.missing {
						write!(f, ", expected {expected}")?;
						if let Some(argument) = expected.strip_prefix('$').and_then(|name| {
							change.info?.arguments.iter().find(|arg| arg.name == name)
						}) {
							write!(f, " ({:?})", argument.kind)?;
						}
					}

					for actual in &change.unexpected {
						write!(
							f,
							", found {} at {}:{} (bytes {}..{})",
							actual.reference,
							actual.line,
							actual.column,
							actual.range.start,
							actual.range.end
						)?;
					}
				}
				Ok(())
			}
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
