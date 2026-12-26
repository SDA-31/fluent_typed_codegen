//! Share the host's structural checks without pulling build dependencies into applications.

/// Preserve the source modules and import Fluent through the consumer's re-export.
/// The generated code needs neither the build error wrapper nor paths into the build tree.
pub(crate) fn runtime_source() -> String {
	format!(
		r#"mod errors {{
{}
use super::super::fluent_syntax;
}}
use errors::SchemaError;

mod references {{
{}
}}

mod validation {{
{}
use super::super::fluent_syntax;
}}
pub(super) use validation::{{Schema, validate_schema}};
"#,
		include_str!("../errors/schema.rs"),
		include_str!("references.rs"),
		include_str!("validation.rs"),
	)
}
