//! Generate typed Rust methods from Fluent translation files.
//!
//! A `greeting` message in `presentation/hud.ftl` becomes a method on
//! the generated `Hud` type. Rust checks calls like `hud.msg_greeting("Ada")`.
//! [fluent-typed](https://docs.rs/fluent-typed/0.11.0/fluent_typed/) formats the message.
//!
//! [Get Started](#get-started) · [Features](#features) ·
//! [Examples](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/README.md#run-an-example) ·
//! [Migration Guide](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/migrations/README.md)
//!
//! # Get Started
//!
//! Start with a binary package on Rust 1.95 or newer.
//! The [minimal application](https://github.com/SDA-31/fluent_typed_codegen/tree/main/examples/minimal)
//! embeds English and Spanish translations and prints `Hello, Ada!`.
//!
//! ## 1. Cargo.toml
//!
//! Add these entries to your application's `Cargo.toml`.
//!
//! ```toml
//! [package.metadata.localization]
//! manifest = "assets/localizations/localization.toml"
//!
//! [dependencies.fluent_typed_codegen]
//! version = "0.4.0"
//! default-features = false
//! features = ["runtime"]
//!
//! [build-dependencies.fluent_typed_codegen]
//! version = "0.4.0"
//! default-features = false
//! features = ["build"]
//! ```
//!
//! ## 2. build.rs
//!
//! Create `build.rs` beside `Cargo.toml`. Cargo runs it to check the catalogs
//! and write the Rust code to `OUT_DIR` by default.
#![cfg_attr(
	feature = "build",
	doc = "To generate a regular Rust module, see [`CatalogBuildOptions::with_output_file_path`]."
)]
//!
#![cfg_attr(feature = "build", doc = "```no_run")]
#![cfg_attr(not(feature = "build"), doc = "```ignore")]
//! fn main() -> std::process::ExitCode {
//!     fluent_typed_codegen::build()
//! }
//! ```
//!
//! ## 3. Translation files
//!
//! Create these three files relative to `Cargo.toml`.
//! The dot tells the generator to look for language directories
//! beside `localization.toml`.
//!
//! **`assets/localizations/localization.toml`**
//!
//! ```toml
//! translations-directory = "."
//! source-language = "en"
//! ```
//!
//! **`assets/localizations/en/presentation/hud.ftl`**
//!
//! ```ftl
//! title = Dashboard
//! # $name (String) - Person to greet.
//! greeting = Hello, { $name }!
//! ```
//!
//! **`assets/localizations/es/presentation/hud.ftl`**
//!
//! ```ftl
//! title = Panel
//! greeting = ¡Hola, { $name }!
//! ```
//!
//! The generator discovers languages from the directories. Annotate arguments
//! in the source language. Here, the `$name` comment defines the argument
//! for `msg_greeting` in both languages.
//!
//! ## 4. src/main.rs
//!
//! [`translations!`] includes the generated API. `embed_manifest!()` embeds the
//! prepared files. `from_manifest` loads the chosen language.
//!
//! ```ignore
//! fluent_typed_codegen::translations!(pub mod texts);
//!
//! fn main() -> Result<(), texts::LoadError> {
//!     let manifest = texts::embed_manifest!();
//!     let locale = texts::Locale::default();
//!     let texts = texts::Translations::from_manifest(locale, &manifest)?;
//!     let hud = texts.presentation().hud();
//!
//!     println!("{}", hud.msg_greeting("Ada"));
//!     Ok(())
//! }
//! ```
//!
//! Run `cargo run`. To print `¡Hola, Ada!`, add `default-language = "es"`
//! to `localization.toml` and run again. `Locale::default()` uses this setting
//! at build time and falls back to `source-language` when you omit it.
//! Run `cargo check` to refresh editor completions.
//!
//! # Features
//!
//! | Feature | When to enable it |
//! | --- | --- |
//! | `build` (default) | In `[build-dependencies]` for `build.rs`, or in a tool that generates Rust code. |
//! | `runtime` | In `[dependencies]` for [`translations!`]. Includes the matching Fluent libraries. |
//! | `manifest` | To read `localization.toml` at runtime with `LocalizationManifest::from_file` or `parse`. |
//! | `cli` | To build the experimental [Cargo command](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/cli.md). Enables `build`. |
//!
//! With all features disabled, [`CatalogConfig`] and [`LocalizationManifest`]
//! use only the standard library. Cargo resolver 2 or 3 keeps the build
//! script's features separate from the application's features.
//!
//! # Load translations
//!
//! - **Embedded files.** Use [`translations!`] to declare the module.
//!   Choose the entire catalog or [embed one module](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/runtime-loading.md#embed-one-module).
//! - **External files.** Use `texts::manifest()` for the layout selected by
//!   `build.rs`. The `from_manifest` call reads the FTL files. Both calls need
//!   only `runtime`. See [`LocalizationManifest::from_config`] for a custom location.
//! - **Custom storage.** Supply [bytes from an archive](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/runtime-loading.md#load-one-module-from-bytes)
//!   or inspect the source with [`LocalizationManifest`].
//! - **Updates.** Validate replacement text before switching catalogs.
//!   Changes to compiled languages, module paths or typed arguments require regeneration.
//!   An application can also [install a new language](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/runtime-loading.md#install-a-language-after-the-build)
//!   that uses the existing schema. For an older file, `new_partial` exposes
//!   checked descriptors and a report of excluded messages.
//!   To inspect a key and its arguments, use a
//!   [message descriptor](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/catalogs.md#inspect-a-message).
//!   Call `try_format` on the descriptor to handle a lookup or formatting error.
#![cfg_attr(
	feature = "runtime",
	doc = "  See [`MessageInfo`] for metadata and [`FormatError`] for failures."
)]
//!
//! # Translation guides
//!
//! - [Handle a formatting error](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/catalogs.md#handle-a-formatting-error) with a generated descriptor.
//! - [Catalog settings](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/configuration.md#catalog-settings)
//!   and [locale inheritance](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/locale-inheritance.md)
//!   explain how to override just the regional differences.
//!   Try the [regional menu](https://github.com/SDA-31/fluent_typed_codegen/tree/main/examples/regional-menu)
//!   to check, export and reload the result.
//! - Keep the original with [`@translate=no`](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/translation-rules.md#keep-the-original).
//!   Limit the rule to selected languages with [`@localeFilterType`](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/translation-rules.md#localefiltertype)
//!   and [`@localeFilterList`](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/translation-rules.md#localefilterlist).
//! - For control over rounding and digit grouping, it's recommended to
//!   [format numbers before translation](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/formatting.md).
//!   You can also pass numbers directly. See the
//!   [ICU4X example](https://github.com/SDA-31/fluent_typed_codegen/tree/main/examples/icu).
//!
//! # Known issues
//!
//! Check these two cases when upgrading to `fluent-typed` 0.11.0.
//!
//! - An `(Element)` inside a select branch can panic during formatting
//!   even after validation succeeds. The descriptor's `try_format` returns
//!   `L10nError::Format` for a mismatched segment layout.
//! - A message inherits arguments from the messages it references. If two
//!   references need different types for the same argument, the build and
//!   `cargo fluent-codegen check` report a missing typed accessor.
//!
//! See [examples and workarounds](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/errors.md#known-issues).
#![cfg_attr(
	feature = "build",
	doc = r#"
# Build tools

Choose the entry point that fits your build.

| Task | API |
| --- | --- |
| Generate from `build.rs` | Return [`build()`] from `main` to print diagnostics and set the exit code. |
| Configure one build | Pass [`CatalogBuildOptions`] to [`build_with_options()`]. |
| Handle errors yourself | Call [`try_build()`] and match [`BuildError`]. |
| Choose the input and output directories | Read [`Settings::from_manifest`] and call [`generate()`]. |
| Add framework code | Implement [`Extension`] and call [`build_with_extension()`], [`try_build_with_extension()`] or [`generate_with_extension()`]. |
| Validate translations | Call [`check()`] for the whole catalog or a specific locale and module. |
| Write FTL bundles during a build | Pass [`FtlOutputOptions`] to [`CatalogBuildOptions::with_ftl_output`]. |
| Prepare files for delivery | Call [`export()`] to write complete FTL files to a new or empty directory. |

Both [`check()`] and [`export()`] can return `Ok` with an invalid report.
Check [`CatalogReport::is_valid`] before using the output.
See [typed errors](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/errors.md#typed-errors)
and [build configuration](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/build.md).
"#
)]
// Keep the error guide's examples under test without appending the guide to the crate page.
#![cfg_attr(all(feature = "build", doctest), doc = include_str!("../docs/errors.md"))]
#![warn(missing_docs)]
mod macros;
#[cfg(feature = "runtime")]
mod message_info;
#[cfg(feature = "runtime")]
pub use message_info::{ArgumentInfo, ArgumentKind, ElementInfo, MessageInfo};
mod manifest;

pub use manifest::{LocalizationManifest, PathOrigin};

#[cfg(feature = "build")]
mod build_io;
#[cfg(feature = "build")]
mod build_options;
#[cfg(feature = "build")]
mod catalog_schema;
#[cfg(feature = "build")]
mod descriptors;
#[cfg(feature = "build")]
pub use build_options::CatalogBuildOptions;
#[cfg(feature = "build")]
pub use catalog_schema::{Attribute, CatalogSchema, Definition, Message, Method, Module};
/// Upstream FTL packaging modes for [`CatalogBuildOptions::with_ftl_output`].
#[cfg(feature = "build")]
pub use fluent_typed::FtlOutputOptions;
#[cfg(feature = "build")]
pub use generation::outcome::{Decision, Origin};
mod errors;
#[cfg(feature = "build")]
pub use errors::{
	BuildError, IoOperation, ModuleMismatch, NameError, NameOwner, SyntaxNode, UpstreamShapeError,
};
mod configuration;
pub use errors::{ConfigError, ConfigField, FieldError, ManifestError, PathError};
#[cfg(feature = "build")]
mod diagnostics;
#[cfg(feature = "build")]
mod discovery;
#[cfg(feature = "build")]
mod embedding;
#[cfg(feature = "build")]
mod extension;
#[cfg(feature = "build")]
mod generation;
#[cfg(feature = "build")]
mod leaf_constructors;
#[cfg(feature = "build")]
mod locale;
#[cfg(feature = "build")]
mod message_types;
#[cfg(feature = "build")]
mod metadata;
mod paths;
#[cfg(feature = "build")]
mod references;
#[cfg(feature = "build")]
mod render;
#[cfg(feature = "runtime")]
mod schema;
#[cfg(feature = "runtime")]
pub use errors::{
	ExcludedMessage, Exclusion, FormatError, ModuleLoadError, PartialReport, SchemaError,
	SchemaMismatch, UnexpectedReference,
};
#[cfg(feature = "runtime")]
#[doc(hidden)]
pub use schema::{accept_module as __accept_module, validate_module as __validate_module};
#[cfg(feature = "build")]
mod settings;
#[cfg(feature = "build")]
mod source;
#[cfg(feature = "build")]
mod tree;
#[cfg(feature = "build")]
mod upstream;

pub use configuration::CatalogConfig;
#[cfg(feature = "build")]
pub use extension::{Extension, Scope};
#[cfg(feature = "cli")]
#[doc(hidden)]
pub use generation::cli_check;
#[cfg(feature = "build")]
pub use generation::{
	CatalogReport, build, build_with_extension, build_with_options, check, export, generate,
	generate_with_extension, try_build, try_build_with_extension, try_build_with_options,
};
#[cfg(feature = "build")]
pub use settings::Settings;

/// Fluent runtime used by the generated accessors, pinned to version 0.11.0.
/// Enabled by `runtime` or `build`; applications need no direct dependency.
#[cfg(feature = "runtime")]
pub use fluent_typed;

// RFC 5646 §4.4.1 recommends at least 35 ASCII characters for fixed-size
// tags. Longer external identifiers are rejected, never truncated.
#[cfg(feature = "runtime")]
const CUSTOM_LOCALE_BYTES: usize = 35;

#[cfg(feature = "runtime")]
#[doc(hidden)]
pub type __LocaleTag = tinystr::TinyAsciiStr<CUSTOM_LOCALE_BYTES>;

/// Fluent syntax types used by generated validation, pinned to version 0.12.0.
/// Enabled by `runtime` or `build`; applications need no direct dependency.
#[cfg(feature = "runtime")]
pub use fluent_syntax;

/// Rust syntax types and `parse_quote!` used by the extension contract.
/// Re-exported so adapters do not need to choose a matching Syn major version.
#[cfg(feature = "build")]
pub use syn;
