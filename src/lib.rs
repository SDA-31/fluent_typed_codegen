//! Generate typed Rust translation APIs from modular Fluent catalogs.
//!
//! Follow [Get Started](https://github.com/SDA-31/fluent_typed_codegen/tree/main#get-started)
//! for a new application or use the
//! [Migration Guide](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/migrations/README.md)
//! to choose the upgrade path from your current version.
//!
//! Language directories are discovered automatically. FTL file paths become
//! named Rust types, and message parameters become typed accessor arguments.
//!
//! Built on [fluent-typed](https://docs.rs/fluent-typed/0.10.1/fluent_typed/), which
//! generates the typed message accessors and provides Fluent formatting. This crate
//! adds module discovery and a typed translation tree around that foundation.
//! Applications choose their own resource loading, active language and presentation layer.
//!
//! # Feature selection
//!
//! - **`build` (default):** discovery, schema validation, source generation and
//!   the `Extension` API for custom integrations. Enable in build-dependencies.
//! - **`runtime`:** [`translations!`] with re-exported `fluent_typed` 0.10.1 and
//!   `fluent_syntax` 0.12.0. Enable in normal dependencies with defaults disabled.
//!   Their versions are pinned by this crate; no direct Fluent dependencies are needed.
//! - **`cli`:** host-side `build` and the experimental [`cargo-fluent-codegen` binary](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/cli.md).
//! - **`manifest`:** optional TOML parsing and file-manifest factory.
//! - **No default features:** std-only source contracts, with no dependencies.
//!   Declaring translations requires `runtime`; `build` includes it on the host.
//!
//! Cargo resolver 2/3 keeps the build and normal feature contexts separate.
//! See [Get Started](https://github.com/SDA-31/fluent_typed_codegen/tree/main#get-started)
//! for the build and runtime dependency declarations.
//!
//! # Configure the consuming package
//!
//! Use Rust 1.95 or newer. Add these entries to `Cargo.toml`, reusing any
//! existing sections.
//!
//! ```toml
//! [build-dependencies]
//! fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["build"] }
//!
//! [dependencies]
//! fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["runtime"] }
//!
//! [package.metadata.localization]
//! catalog = "assets/localizations/localization.toml"
//! ```
//!
//! Keep generation explicit in `build.rs` beside Cargo.toml.
//!
//! ```ignore
//! fn main() -> std::process::ExitCode {
//!     fluent_typed_codegen::build()
//! }
//! ```
//!
//! # Add translations
//!
//! Create `assets/localizations/localization.toml` at the package-relative
//! `catalog` path. Both settings below are required. The dot tells the
//! generator to look for locale folders beside this TOML file.
//!
//! ```toml
//! translations-directory = "."
//! source-language = "en"
//! ```
//!
//! `Locale::default()` selects the language configured at build time by
//! `default-language`. If you omit that key, it selects `source-language`.
//! The source language defines the typed API in either case.
//!
//! In `assets/localizations/en/presentation/hud.ftl`, supply
//! argument annotations in the source language.
//!
//! ```ftl
//! title = Dashboard
//! # $name (String) - Person to greet.
//! greeting = Hello, { $name }!
//! ```
//!
//! Put the Spanish translation in `assets/localizations/es/presentation/hud.ftl`.
//!
//! ```ftl
//! title = Panel
//! greeting = ¡Hola, { $name }!
//! ```
//!
//! # Use the generated API
//!
//! In `src/main.rs`, include the output and embed the prepared files.
//!
//! ```ignore
//! fluent_typed_codegen::translations!(pub mod texts);
//!
//! fn main() -> Result<(), texts::LoadError> {
//!     let manifest = texts::embed_manifest!();
//!     let translations = texts::Translations::from_manifest(texts::Locale::default(), &manifest)?;
//!     println!("{}", translations.presentation().hud().msg_greeting("Ada"));
//!     Ok(())
//! }
//! ```
//!
//! Run `cargo run` to print the greeting. Add `default-language = "es"` to
//! `localization.toml` and run again for Spanish. `cargo check` also regenerates for IDE
//! indexing. The [runnable Rust example](https://github.com/SDA-31/fluent_typed_codegen/tree/main/examples/minimal)
//! shows additional typed calls. The same key can have different argument types
//! in different modules.
//!
//! # Regional translations
//!
//! The generator discovers locales from directories and `[locales.<tag>]` tables.
//! Append `[locales.es-MX]` with `parent = "es"` to the TOML above to add Mexican
//! Spanish. Supply local overrides as needed. A message replaces its parent
//! value and all attributes together. The startup language does not affect
//! parent selection.
//!
//! - [Catalog settings](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/configuration.md)
//!   lists the keys in `localization.toml`.
//! - [Locale inheritance](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/locale-inheritance.md)
//!   explains which parent supplies a missing translation.
//! - [Translation rules and locale filters](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/translation-rules.md)
//!   covers `@translate=no`, `@localeFilterType` and `@localeFilterList`.
//! - [Cargo CLI reference](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/cli.md)
//!   explains how to check a catalog and export complete FTL files.
//! - [Regional menu](https://github.com/SDA-31/fluent_typed_codegen/tree/main/examples/regional-menu)
//!   shows a working application that uses a regional override and an inherited message.
//!
//! Review the
//! [known upstream limitations](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/errors.md#known-upstream-limitations)
//! before using structured messages.
//!
//! # Output and checked loading
//!
//! Cargo entrypoints emit Rust, per-module FTL and source metadata into `OUT_DIR`.
//! Keep that output under target/ and out of source control. `generate` also
//! accepts an explicit tool-owned output directory for custom build frontends.
//! Failed generation can leave partial output; always propagate build errors.
//!
//! Generated leaves expose checked `new(locale, bytes)`, safe `new_unchecked`,
//! and standalone `validate`. Constructors take `Into<Vec<u8>>`: owned buffers
//! are moved and slices are copied.
//! `Translations::from_modules` validates and parses caller-supplied FTL strings before
//! returning a snapshot. Compatible prose edits can be loaded without rebuilding;
//! changes to the schema or language/module inventory require regeneration.
//! These runtime methods perform no filesystem reads. File loading and replacing
//! snapshots are caller-controlled, not a filesystem watcher.
//! Sources can come from decoded archive entries or any application-owned buffers;
//! module keys remain paths below the locale directory, not storage URLs. The
//! returned snapshot retains no input borrows. Read a coherent revision before
//! parsing and replace application state only after validation succeeds. Archive
//! I/O and pack installation remain application choices; there is no implicit fallback.
//! Generated `from_manifest` constructors read files through a
//! [`LocalizationManifest`] contract, while
//! `texts::embed_manifest!()` includes complete, prepared FTL modules.
//! Without that macro invocation, generated APIs contain no FTL payload.
//! The embedded macro is crate-local. It accepts only an empty invocation for the
//! complete tree or a block of named manifest constants for selected scopes.
//! Ordinary catalog imports and aliases remain unrestricted.
//! Unselected FTL is not included even in unoptimized builds without LTO or stripping.
//!
//! Named embedded manifests use selectors relative to this translation tree:
//!
//! ```ignore
//! texts::embed_manifest! {
//!     pub const HUD = presentation::Hud;
//!     const COMPLETE = Translations;
//! }
//!
//! use texts::presentation::Hud as Interface;
//! let manifest = &HUD;
//! let config = manifest.config();
//! let hud = Interface::from_manifest(texts::Locale::En, manifest)?;
//! ```
//!
//! These constants have type [`LocalizationManifest`]. They contain source bytes,
//! not parsed catalogs. A private localization module can export its constants and
//! catalog aliases without exposing its generated tree. Selectors are generated
//! schema paths, independent of application imports; strings and type aliases are
//! rejected as selectors. Attributes such as `#[cfg(...)]` apply to each declaration.
//! Reading bytes borrows the selected static data; [`LocalizationManifest::config`]
//! initializes shared metadata on first access. Bind `let manifest = &HUD;` before
//! retaining a borrow of that metadata. Fluent parsing happens in `from_manifest`.
//!
//! See the [complete loading recipes](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/runtime-loading.md)
//! for bytes, files, embedding, all languages and explicit module lifetimes.
//!
//! # Numbers, plural selection and presentation
//!
//! Native Fluent numeric selectors remain available; this generator does not
//! replace upstream argument types or select-expression behavior. For numbers,
//! percentages, currencies and dates, it's recommended to use dedicated
//! [ICU](https://unicode-org.github.io/icu/userguide/format_parse/) or
//! [ICU4X](https://docs.rs/icu/) formatters. Formatting policies and component
//! stability belong to the application.
//! For decimal text, use [DecimalFormatter](https://docs.rs/icu_decimal/latest/icu_decimal/struct.DecimalFormatter.html).
//! If grammar must follow visible precision, pass the same prepared Decimal to
//! [PluralRules](https://docs.rs/icu_plurals/latest/icu_plurals/struct.PluralRules.html).
//! In the example, `$plural` selects the branch and `$value` displays the number.
//! Annotate both as `(String)` in source FTL and call `msg_remaining(plural, value)`.
//! The [runnable example](https://github.com/SDA-31/fluent_typed_codegen/tree/main/examples/minimal)
//! uses ICU formatters directly. The host's ICU4X locale fallback data serves
//! parent selection. Respect ICU's operand limits for arbitrary-precision input.
//! A [compact ICU walkthrough](https://github.com/SDA-31/fluent_typed_codegen/tree/main#icu-example)
//! shows reusable formatters and a numeric input. Catalogs and formatters can be
//! kept in application state; the application decides when to recompute strings
//! and how to use the result.
//!
//! String categories match literal Fluent keys such as `[one]`; unmatched strings
//! select the starred default. Numeric exact matches such as `[1]` still require
//! a numeric selector. Keep number formatting aligned with the snapshot's locale.
//! Number formatting and Fluent interpolation isolation do not implement RTL
//! layout, glyph shaping or fonts; those belong to the application's renderer.
//!
//! # Custom integrations
//!
//! With `build`, `Extension` adds an entrypoint decorated with typed Rust syntax,
//! while preserving the plain generated API. It can add attributes, imports or
//! application-specific registration code. See the
//! [extension guide](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/build.md#framework-extensions)
//! for its syntax hooks and consumer-compilation requirements.
//! Repository links follow main; this API reference describes the viewed version.
#![cfg_attr(feature = "build", doc = include_str!("../docs/errors.md"))]
#![warn(missing_docs)]
mod macros;
mod manifest;

pub use manifest::LocalizationManifest;

#[cfg(feature = "build")]
mod build_io;
mod errors;
#[cfg(feature = "build")]
pub use errors::{
	BuildError, IoOperation, ModuleMismatch, NameError, NameOwner, SchemaError, SyntaxNode,
	UpstreamShapeError,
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
#[cfg(feature = "build")]
mod schema;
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
#[cfg(feature = "build")]
pub use generation::{
	CatalogReport, build, build_with, check, export, from_cargo, from_cargo_with, generate,
	generate_with,
};
#[cfg(feature = "build")]
pub use settings::Settings;

/// Fluent runtime used by the generated accessors, pinned to version 0.10.1.
/// Enabled by `runtime` or `build`; applications need no direct dependency.
#[cfg(feature = "runtime")]
pub use fluent_typed;

/// Fluent syntax types used by generated validation, pinned to version 0.12.0.
/// Enabled by `runtime` or `build`; applications need no direct dependency.
#[cfg(feature = "runtime")]
pub use fluent_syntax;

/// Rust syntax types and `parse_quote!` used by the extension contract.
/// Re-exported so adapters do not need to choose a matching Syn major version.
#[cfg(feature = "build")]
pub use syn;
