# Changelog

Notable changes are recorded here using
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html);
before 1.0, a minor release can introduce incompatible API changes.

## 0.4.0

See the [migration from 0.3.0](docs/migrations/migration-0.3.0.md).

### Added

- External language packs can use the compiled message schema. Load complete
  scopes as usual or [keep compatible messages from an older file](docs/runtime-loading.md#use-an-older-translation)
  with `new_partial` and inspect exclusions through checked descriptors.
- Prepared FTL includes [argument types](docs/cli.md#argument-types-in-exported-files).
  Checked loading detects conflicting annotations while accepting unmarked files.

- Framework adapters can use `LocalizationManifest::from_package` and
  [`path_origin()`](docs/build.md#file-paths-in-generated-adapters) to distinguish
  Cargo paths from addresses supplied by the application.
- Regional translations can override individual messages and terms. A locale
  declared in TOML can inherit a whole module without a local file.
- Source-language comments can combine `@translate=yes` or `@translate=no`
  with `@localeFilterType` and `@localeFilterList` to
  [keep the original in selected locales](docs/translation-rules.md#choose-languages).
- Grouped build diagnostics expose individual input errors through
  `BuildError::Validation` and `CatalogReport::causes()`.
- The host `check` and `export` APIs and experimental `cargo fluent-codegen`
  command support scoped checks, origin reports, duplicate review, summaries
  and standalone FTL delivery. The executable requires the `cli` feature.
- Diagnostics identify affected locales and warn when the direct parent
  changes between successful builds in the same output directory.

### Changed

- **Breaking** — [handle external languages](docs/migrations/README.md#handle-external-languages-and-older-files)
  in exhaustive matches on `Locale`. Parsing accepts compatible external tags.
  `Locale::iter()` continues to list only compiled languages.

- **Breaking** — [update fluent-typed to 0.11.0](docs/migrations/migration-0.3.0.md#update-fluent-typed).
  Generated methods and descriptors now accept arguments from referenced
  messages. Checked loading catches more incompatible translations.

- **Breaking** — generated `Locale::default()` now selects the
  [startup language](docs/migrations/migration-0.3.0.md#check-the-startup-language)
  configured at build time. `SOURCE_LANGUAGE` still identifies the language
  that defines the typed API.
- **Breaking** — automatic parent selection now resolves some omissions that
  used to fail. Use `inheritance = "root"` for an independent locale. Locale
  tables and translation directives are now interpreted and validated.
- **Breaking** — stricter validation rejects broken references and cycles in
  unused local terms, colliding message and term names, and translations
  that remove a structured accessor promised by the original.
- **Breaking** — `localization.toml` now requires `translations-directory`.
  Rename `languages-directory` to `translations-directory` if you used the old key.
  Use `translations-directory = "."` for locale folders beside the TOML file.
- [`default-language`](docs/configuration.md#catalog-settings) is now optional.
  When omitted, the generator and runtime manifest use `source-language`.
- Embedded manifests use complete prepared FTL. Package exported modules for
  external loading when using partial sources. Runtime constructors continue
  to accept complete modules without loading parents.
- Build output keeps identical files untouched and tracks obsolete prepared,
  staged and per-module files for cleanup.

## [0.3.0] - 2026-11-08

See the [migration from 0.2.2](docs/migrations/migration-0.2.2.md).

### Added

- Generated root, group and leaf wrappers implement `Debug`.
- The `runtime` feature re-exports pinned fluent-typed 0.10.1 and fluent-syntax
  0.12.0 for generated consumers, without separate Fluent dependencies.

### Changed

- **Breaking:** generated `new` and `new_unchecked` accept `Into<Vec<u8>>`,
  matching fluent-typed. Vec/String inputs transfer their allocation; slices
  are copied. Replace `&Vec<u8>` inputs with `.as_slice()` when retaining a buffer.
- **Breaking:** generated structured `(Element)` accessors now use the `msg_`
  message prefix, such as `msg_prompt`, matching plain accessors. Their result
  types and fields are unchanged.
- **Breaking:** applications using `fluent_typed_codegen::translations!` must
  enable `runtime` on the normal dependency. Direct Fluent dependencies are
  replaced by crate re-exports.
- Use fluent-typed 0.10.1 with explicit language-negotiation generation. Normal
  and host build features remain isolated; the macro-only graph stays dependency-free.
- Checked loading uses upstream's public message contracts directly. Additional
  reference/function/argument checks may reject invalid translations that used
  to compile and fail during formatting; fix FTL identified by the build warning.
- File manifests preserve acquired buffer ownership through leaf and complete
  catalog loading. Borrowed constructors and embedded source semantics remain.

### Fixed

- Preserve fluent-typed 0.10.1 fixes for Rust keyword arguments, accessor-local
  name clashes and quoted/backslashed language names. Generated-name collisions
  are reported as typed upstream build errors before compiling the output.
- Ignore hidden locale and module directories such as `.history`, matching
  upstream discovery. Symbolic links remain rejected.

## [0.2.2] - 2026-10-05

See the [migration from 0.2.1](https://github.com/SDA-31/fluent_typed_codegen/blob/479230459f88a3d04199f6a0ae3435e77c03b8db/docs/migrations/migration-0.2.1.md).

### Added

- Typed `ConfigError` and `BuildError` with recognized fields, path reasons,
  filesystem operations, module differences and original parser/I/O/upstream causes.

- Named `LocalizationManifest` constants through `embed_manifest! { ... }`,
  with relative schema selectors, visibility, attributes and multiple declarations.
- Package-relative `catalog` paths may use `..` for shared translation sources.

### Changed

- **Breaking:** configuration parsers and explicit generation entrypoints return
  typed errors instead of `String`; `ManifestError` has typed configuration and
  virtual-origin variants. `build() -> ExitCode` remains unchanged.

- **Breaking:** Cargo metadata contains only `catalog`, relative to Cargo.toml;
  direct `Settings` and generated metadata no longer expose an asset root.
- **Breaking:** `CATALOG_PATH` replaces `CATALOG_ASSET_PATH` and retains the build
  filesystem path without interpreting engine asset addresses.
- Embedded constants borrow static module entries and initialize shared metadata
  on first access, without constructing an additional lookup index.
- Unknown configuration fields are ignored; recognized fields remain validated.

### Removed

- **Breaking:** selective expression arguments to `embed_manifest!`, including
  `module = ...`; use constant declarations. The empty invocation is retained.
- **Breaking:** generated `ASSET_ROOT`, `Settings::asset_root` and the former
  leaf-name helper macros that confused catalog types with embedding operations.

## [0.2.1] - 2026-09-28

### Fixed

- Embedded module lookup builds a shared index on first use instead of scanning
  every embedded entry for each request. Large `read_modules` calls no longer
  spend quadratic time finding their source bytes; payloads remain borrowed.

## [0.2.0] - 2026-09-28

Follow the [migration from 0.1.4](https://github.com/SDA-31/fluent_typed_codegen/blob/479230459f88a3d04199f6a0ae3435e77c03b8db/docs/migrations/migration-0.1.4.md)
for dependency updates and before/after initialization examples.

### Added

- Checked leaf construction, optional unchecked construction, standalone
  validation and typed errors with module/locale context.
- Explicit file and embedded source contracts through `LocalizationManifest`;
  optional `manifest` support parses TOML without importing the generator.
- `load_all` and `load_all_unchecked` for complete sets of known languages.
- Typed `embed_manifest!` selection for a leaf, group or complete tree, including
  `use` aliases. Unselected FTL stays out of unoptimized binaries too.
- Metadata and integration hooks for assembling scopes from already parsed children.

### Changed

- **Breaking:** `Translations::from_modules` returns generated `LoadError`
  instead of `String`.
- **Breaking:** manual output includes require the `__fluent_codegen` support
  alias; extension `Scope` gains logical scope and leaf paths.
- Generation prepares a schema without mandatory FTL payloads. Applications
  explicitly choose storage, validation policy and module lifetimes.

### Removed

- **Breaking:** generated `Locale::load` and `Translations::embedded`;
  use explicit byte or manifest constructors.
- **Breaking:** embedded source text in `MODULES`; entries contain only locale
  and logical module path.

Typed message accessor signatures are unchanged. Upstream copies/reparsing remain;
this release does not introduce automatic fallback or caching.

## [0.1.4] - 2026-09-22

### Changed

- Clarify setup, explicit build-time generation and the relationship to fluent-typed.
- Demonstrate application-owned ICU formatting and plural-category selection.
- Document storage-independent `from_modules` loading, original FTL pack layout,
  generated metadata and input ownership, including generated Rustdoc.
- Add coverage for owned virtual sources and move example regression tests into
  `examples/minimal/tests/`, keeping the runnable example focused on API usage.

This documentation release changes no public API or parsing behavior.
Earlier releases predate this changelog.

[0.3.0]: https://github.com/SDA-31/fluent_typed_codegen/compare/v0.2.2...v0.3.0
[0.2.2]: https://github.com/SDA-31/fluent_typed_codegen/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/SDA-31/fluent_typed_codegen/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/SDA-31/fluent_typed_codegen/compare/2920a0a7dd214cb1027e6e905974f2d5c3d79013...dd942499e953f28722e7dd9186555a56121064d7
[0.1.4]: https://github.com/SDA-31/fluent_typed_codegen/compare/2c16cd6b05150a552661419ec9771ec3fc0e36a3...2920a0a7dd214cb1027e6e905974f2d5c3d79013
