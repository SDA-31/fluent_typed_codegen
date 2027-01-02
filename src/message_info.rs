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

/// One value passed to the generated accessor, in Rust argument order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArgumentInfo {
	/// Original Fluent variable name without the dollar sign.
	pub name: &'static str,
	/// Identifier in the generated Rust signature.
	pub parameter: &'static str,
	/// The [`ArgumentKind`] determines which values the generated method accepts.
	pub kind: ArgumentKind,
}

/// One inline marker, in output order. A marker may occur more than once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElementInfo {
	/// Name of the variable or term used as a marker.
	pub name: &'static str,
	/// Whether this marker refers to a term.
	pub is_term: bool,
}

/// Static description of a message, attribute, or group without a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageInfo {
	/// Fluent message identifier.
	pub key: &'static str,
	/// Original attribute name, if this entry describes an attribute.
	pub attribute: Option<&'static str>,
	/// Values supplied by the caller, in Rust argument order. See [`ArgumentInfo::kind`]
	/// for the accepted type and [`Self::elements`] for inline markers.
	pub arguments: &'static [ArgumentInfo],
	/// Inline markers, in output order. Each [`ElementInfo`] identifies a variable or term.
	pub elements: &'static [ElementInfo],
	#[doc(hidden)]
	pub __has_value: bool,
}

impl MessageInfo {
	/// Returns false for a message that only provides attributes.
	pub const fn has_value(&self) -> bool {
		self.__has_value
	}
}
