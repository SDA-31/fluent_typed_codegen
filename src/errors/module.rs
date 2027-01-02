//! Preserve the stage that first rejected a translation module.
use crate::SchemaError;
use fluent_typed::L10nError;
use std::{error::Error, fmt, str::Utf8Error};

/// The original cause of a generated module's loading failure.
#[derive(Debug)]
#[non_exhaustive]
pub enum ModuleLoadError {
	/// Checked loading rejected the input before parsing.
	Utf8(Utf8Error),
	/// The module's syntax, references or public contract changed.
	Schema(SchemaError),
	/// Fluent rejected the bytes during validation or construction.
	/// Box the large diagnostic so a generated load error can also carry
	/// the complete external locale inline.
	Upstream(Box<L10nError>),
	/// Every expected message was excluded, including attribute-only messages.
	NoUsableMessages(crate::PartialReport),
}

impl ModuleLoadError {
	/// Borrow the original Fluent failure, including one retained in a rejected report.
	pub fn l10n_error(&self) -> Option<&L10nError> {
		match self {
			Self::Upstream(error) => Some(error),
			Self::NoUsableMessages(report) => report
				.issues()
				.iter()
				.find_map(|issue| issue.cause.l10n_error()),
			_ => None,
		}
	}

	/// Borrow the schema failure, including one retained in a rejected report.
	pub fn schema_error(&self) -> Option<&SchemaError> {
		match self {
			Self::Schema(error) => Some(error),
			Self::NoUsableMessages(report) => report
				.issues()
				.iter()
				.find_map(|issue| issue.cause.schema_error()),
			_ => None,
		}
	}
}

impl fmt::Display for ModuleLoadError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Utf8(e) => e.fmt(f),
			Self::Schema(e) => e.fmt(f),
			Self::Upstream(e) => e.fmt(f),
			Self::NoUsableMessages(report) => write!(f, "no usable messages: {report}"),
		}
	}
}

impl Error for ModuleLoadError {
	fn source(&self) -> Option<&(dyn Error + 'static)> {
		Some(match self {
			Self::Utf8(e) => e,
			Self::Schema(e) => e,
			Self::Upstream(e) => e.as_ref(),
			Self::NoUsableMessages(report) => report,
		})
	}
}
