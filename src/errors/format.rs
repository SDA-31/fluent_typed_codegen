//! Immutable evidence retained by a limited catalog and any failed calls on it.
use crate::{MessageInfo, ModuleLoadError};
use fluent_typed::L10nError;
use std::{collections::BTreeMap, error::Error, fmt, ops::Range, sync::Arc};

/// An incompatibility detected when accepting a file for partial use.
#[derive(Debug)]
pub struct Exclusion {
	/// Original Fluent key, including an attribute or term sigil when applicable.
	pub key: String,
	/// UTF-8 byte range of the offending token or declaration, when present.
	pub range: Option<Range<usize>>,
	/// Other public messages excluded because they use this entry.
	pub dependents: Vec<String>,
	/// Typed reason for the exclusion.
	pub cause: ModuleLoadError,
}

#[derive(Debug, Default)]
struct Findings {
	path: &'static str,
	issues: Vec<Exclusion>,
	by_message: BTreeMap<String, Vec<usize>>,
}

/// Reasons a file cannot serve every generated accessor. Clones share the report.
#[derive(Debug, Clone)]
pub struct PartialReport(Arc<Findings>);

impl PartialReport {
	/// Start with the verified state of a complete module.
	#[doc(hidden)]
	pub fn __complete(path: &'static str) -> Self {
		Self(Arc::new(Findings {
			path,
			..Findings::default()
		}))
	}

	pub(crate) fn new(
		path: &'static str,
		issues: Vec<Exclusion>,
		by_message: BTreeMap<String, Vec<usize>>,
	) -> Self {
		Self(Arc::new(Findings {
			path,
			issues,
			by_message,
		}))
	}

	/// Logical FTL path below the chosen locale.
	pub fn path(&self) -> &'static str {
		self.0.path
	}

	/// All original issues, including obsolete messages without a descriptor.
	pub fn issues(&self) -> &[Exclusion] {
		&self.0.issues
	}

	/// Whether the file passed the entire contract.
	pub fn is_empty(&self) -> bool {
		self.0.issues.is_empty()
	}

	/// Check an accessor before converting any arguments.
	#[doc(hidden)]
	pub fn __require(&self, info: &'static MessageInfo) -> Result<(), FormatError> {
		if self.0.by_message.contains_key(info.key) {
			return Err(FormatError::Excluded(ExcludedMessage {
				path: self.path(),
				key: info.key,
				attribute: info.attribute,
				report: self.clone(),
			}));
		}

		Ok(())
	}
}

impl fmt::Display for PartialReport {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(
			f,
			"{}: {} incompatibilities",
			self.path(),
			self.issues().len()
		)?;

		for issue in self.issues() {
			write!(f, "\n{}: {}", issue.key, issue.cause)?;
		}

		Ok(())
	}
}

impl Error for PartialReport {
	fn source(&self) -> Option<&(dyn Error + 'static)> {
		self.issues()
			.first()
			.map(|issue| &issue.cause as &dyn Error)
	}
}

/// A call on a message excluded when its source was loaded.
#[derive(Debug, Clone)]
pub struct ExcludedMessage {
	/// Logical path of the requested module.
	pub path: &'static str,
	/// Requested message, which can differ from the source of the failure.
	pub key: &'static str,
	/// Requested attribute, if any.
	pub attribute: Option<&'static str>,
	report: PartialReport,
}

impl ExcludedMessage {
	/// Only the issues that prevent this particular call.
	pub fn issues(&self) -> impl ExactSizeIterator<Item = &Exclusion> {
		self.report
			.0
			.by_message
			.get(self.key)
			.map_or(&[][..], Vec::as_slice)
			.iter()
			.map(|&index| &self.report.issues()[index])
	}
}

impl fmt::Display for ExcludedMessage {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}: {}", self.path, self.key)?;

		if let Some(attr) = self.attribute {
			write!(f, ".{attr}")?;
		}

		write!(f, " is excluded")?;

		for issue in self.issues() {
			write!(f, "\n{}: {}", issue.key, issue.cause)?;
		}

		Ok(())
	}
}

impl Error for ExcludedMessage {
	fn source(&self) -> Option<&(dyn Error + 'static)> {
		self.issues().next().map(|issue| &issue.cause as &dyn Error)
	}
}

/// An individual checked call failed before or during formatting.
#[derive(Debug)]
#[non_exhaustive]
pub enum FormatError {
	/// This message did not satisfy the compiled contract.
	Excluded(ExcludedMessage),
	/// Fluent failed while evaluating a compatible message.
	Fluent(L10nError),
}

impl FormatError {
	/// Borrow the original Fluent error, including a validation error in an exclusion.
	pub fn l10n_error(&self) -> Option<&L10nError> {
		match self {
			Self::Excluded(excluded) => {
				excluded.issues().find_map(|issue| issue.cause.l10n_error())
			}
			Self::Fluent(error) => Some(error),
		}
	}
}

impl From<L10nError> for FormatError {
	fn from(error: L10nError) -> Self {
		Self::Fluent(error)
	}
}

impl fmt::Display for FormatError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Excluded(error) => error.fmt(f),
			Self::Fluent(error) => error.fmt(f),
		}
	}
}

impl Error for FormatError {
	fn source(&self) -> Option<&(dyn Error + 'static)> {
		Some(match self {
			Self::Excluded(error) => error,
			Self::Fluent(error) => error,
		})
	}
}
