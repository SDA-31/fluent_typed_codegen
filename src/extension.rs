//! Opt-in Rust syntax decoration for integrations, without runtime dependencies.
use syn::{Attribute, Ident, Item, ItemStruct, ItemUse, Path};

/// A generated type and its path of accessor calls from the root snapshot.
///
/// Describes root, group and leaf wrappers only, not locales or message payloads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
	/// Rust type path relative to the generated root, e.g. `presentation::Hud`.
	pub type_path: Path,
	/// Rust method names, e.g. `["presentation", "hud"]`; empty for the root.
	pub accessors: Vec<Ident>,
	/// Extensionless logical scope path; empty for the root.
	pub logical_path: String,
	/// Logical FTL path for a leaf, or `None` for the root and directory groups.
	pub module_path: Option<String>,
}

impl Scope {
	/// Whether this scope is a direct child of `parent` in the same catalog.
	///
	/// This compares the generated accessor path, including raw identifiers.
	/// Filter the scopes in their original order to preserve declaration order.
	pub fn is_child_of(&self, parent: &Self) -> bool {
		self.accessors
			.split_last()
			.is_some_and(|(_, ancestors)| ancestors == parent.accessors)
	}
}

/// Generate a second Rust module for a framework integration.
///
/// Call [`build_with_extension`](crate::build_with_extension) from `build.rs` or
/// [`generate_with_extension`](crate::generate_with_extension) from a tool. Both keep the
/// plain `translations.rs` and add the file named by [`Self::filename`].
/// The two modules use the same translation data.
///
/// # Example
///
/// This adapter adds a constant to `adapter.rs` with the number of generated
/// scopes. Each [`Scope`] represents the root, a group or a file.
/// Use the re-exported [`syn::parse_quote!`] to construct syntax nodes.
///
/// ```
/// use fluent_typed_codegen::{Extension, Scope, syn::{Attribute, Item, parse_quote}};
///
/// struct Adapter;
///
/// impl Extension for Adapter {
///     fn filename(&self) -> &str {
///         "adapter.rs"
///     }
///
///     fn type_attributes(&self) -> Vec<Attribute> {
///         vec![parse_quote!(#[allow(dead_code)])]
///     }
///
///     fn root_items(&self, scopes: &[Scope]) -> Vec<Item> {
///         let count = scopes.len();
///
///         vec![parse_quote!(pub const SCOPE_COUNT: usize = #count;)]
///     }
/// }
/// ```
///
/// # Hook requirements
///
/// Hooks return typed syntax nodes. Leave file access to the generator and
/// provide any dependencies the generated code uses in the consuming crate.
/// The generator validates syntax and rejects opaque `Verbatim` nodes.
/// Compile the application to check names, types and macro bodies.
/// A panic in a hook propagates to the caller.
///
/// Passing a string in place of an attribute fails at compile time.
///
/// ```compile_fail
/// use fluent_typed_codegen::syn::Attribute;
///
/// fn attributes() -> Vec<Attribute> {
///     vec!["#[allow(dead_code)]".into()]
/// }
/// ```
pub trait Extension {
	/// Additional `.rs` filename directly inside the output directory.
	/// Must not contain a path or use `translations.rs` or `locale_modules.rs`, which belong to the generator.
	fn filename(&self) -> &str;

	/// Use declarations before the tree at its root.
	fn root_imports(&self) -> Vec<ItemUse> {
		Vec::new()
	}

	/// Imports inside every nested directory namespace (not the upstream leaf).
	fn scope_imports(&self) -> Vec<ItemUse> {
		Vec::new()
	}

	/// Attributes attached to every root, group and leaf wrapper.
	fn type_attributes(&self) -> Vec<Attribute> {
		Vec::new()
	}

	/// Decorate a complete root, group or leaf declaration, including its docs,
	/// `Clone`/`Debug` derives and [`Self::type_attributes`]. The default leaves it unchanged.
	/// An adapter may wrap it in a runtime-owned item macro to select attributes
	/// in the consumer's dependency graph rather than the build script's graph.
	/// Preserve the declaration's name, visibility, fields and existing attributes:
	/// generated implementations and constructors still refer to that exact type.
	fn type_declaration(&self, declaration: ItemStruct) -> Item {
		Item::Struct(declaration)
	}

	/// Extra normalized snake_case branch and leaf names forbidden at any depth.
	/// Supply keyword names without the `r#` prefix, e.g. `type`.
	fn reserved_names(&self) -> &[&str] {
		&[]
	}

	/// Items appended at the root, with root-first depth-first wrapper descriptors.
	/// Siblings are ordered by normalized Rust identifiers; locale and message
	/// payload types are excluded from `scopes`. If this hook or [`Self::schema_items`]
	/// supplies a root `fn manifest`, the adapter keeps its own constructor.
	fn root_items(&self, _scopes: &[Scope]) -> Vec<Item> {
		Vec::new()
	}

	/// Add items after [`Self::root_items`] using the checked message signatures.
	///
	/// # Errors
	/// Return a reason to stop generation before replacing any deliverables.
	fn schema_items(
		&self,
		_schema: &crate::CatalogSchema<'_>,
	) -> Result<Vec<Item>, Box<dyn std::error::Error + 'static>> {
		Ok(Vec::new())
	}
}
