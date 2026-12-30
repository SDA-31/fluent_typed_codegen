//! Runtime metadata common to all generated catalogs.

/// Argument type inferred by Fluent from the source message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgumentKind {
	/// A value implementing `AsRef<str>`.
	String,
	/// A value convertible to a Fluent number.
	Number,
	/// An explicit boolean.
	Boolean,
	/// An argument convertible to a generic Fluent value.
	Value,
}
