# Migrate from fluent_typed_codegen 0.2.1 to 0.4.0

Update build configuration and selective embedding before rebuilding your
application. Also apply the [fluent-typed 0.10 changes](migration-0.2.2.md), including
structured accessor prefixes and the `Into<Vec<u8>>` constructor contract.
Slice arguments remain supported. Use `.as_slice()` for `&Vec<u8>` inputs.

## Update both dependencies

```toml
[dependencies]
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["runtime"] }

[build-dependencies]
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["build"] }

[patch.crates-io]
fluent_typed_codegen = { path = "../fluent_typed_codegen" }
```

Remove direct Fluent dependencies used only by generated translations; `runtime`
provides pinned `fluent_typed` and `fluent_syntax` re-exports. Retain the optional
`manifest` feature alongside `runtime` for file-manifest parsing.
Generation remains an explicit `fluent_typed_codegen::build()` call in `build.rs`.
The `translations!` declaration is unchanged. Adjust the patch path to your
0.4.0 checkout. Workspace patches belong in the workspace root.

## Use one catalog path

Before:

```toml
[package.metadata.localization]
asset-root = "assets"
catalog = "localizations/localization.toml"
```

After:

```toml
[package.metadata.localization]
catalog = "assets/localizations/localization.toml"
```

The path is relative to the consuming package's `Cargo.toml`. `../` can locate
shared sources outside that package. In `localization.toml`, the
[required translation directory](migration-0.3.0.md#review-your-catalogs)
is relative to that file. Use `translations-directory = "."` for adjacent locale folders.

For direct generator calls, remove `Settings::asset_root` and use
`Settings { catalog: "assets/localizations/localization.toml".into() }`.
Generated `ASSET_ROOT` is removed; `CATALOG_PATH` replaces `CATALOG_ASSET_PATH`
and retains the package-relative filesystem input. Engine asset roots, ZIP keys
and runtime installation paths are application responsibilities. Do not blindly
rename an old engine-address constant into a filesystem path.

Unknown top-level settings are ignored. The `[locales.<tag>]` tables
accept only `inheritance` and `parent`.
Recognized fields still require valid values. A leftover `asset-root` has no
effect: adjust `catalog` even if you keep extra metadata. TOML syntax must remain
valid, and both names of the translation-directory field cannot be supplied.

## Declare selective embedded manifests

Before, a selector was supplied as an expression argument:

```rust,ignore
let hud_only = texts::embed_manifest!(module = texts::presentation::Hud);
```

After, declare a named manifest at module scope:

```rust,ignore
texts::embed_manifest! {
    pub const HUD = presentation::Hud;
    const PRESENTATION = Presentation;
}
```

Keep ordinary catalog aliases in application code:

```rust,ignore
use texts::presentation::Hud as Interface;
let hud = Interface::from_manifest(texts::Locale::En, &HUD)?;
```

Each constant has type `LocalizationManifest`. Selectors are relative paths in
the generated schema, without the `texts::` prefix. Imported type aliases remain
usable for catalogs and resources; they are not selectors. Visibility,
attributes and several declarations in one block are supported. A private
localization module can re-export its manifest constants and catalog aliases.

Only two macro forms remain: `texts::embed_manifest!()` for the whole tree and
`texts::embed_manifest! { ... }` for constants. Selector expression arguments,
including `module = ...`, are removed. The generated leaf types no longer share
their names with callable helper macros.

Constants contain selected static source bytes, not parsed catalogs. Metadata is
initialized on first access; reading bytes borrows static payloads. Parsing still
happens when constructing a catalog. Unselected FTL remains absent from debug
binaries without relying on optimization or stripping. Selected static bytes
remain for the executable's lifetime even after a parsed catalog is dropped.

Run your application tests after regeneration. See the [loading recipes](../loading.md)
for byte and file sources, and the [changelog](../../CHANGELOG.md) for release details.

## Typed configuration and build errors

Configuration parsers now return `ConfigError`, and explicit generation functions
return `BuildError` instead of `String`. The standard `build() -> ExitCode` call
is unchanged. Update custom `Result<(), String>` signatures to the typed error,
or convert to a string deliberately at the application boundary.

`ManifestError::Config { source }` replaces string configuration/path diagnostics;
`ManifestError::RequiresLoader { origin }` identifies virtual manifest origins.
The error enums are non-exhaustive: include a wildcard arm in application matches.
Underlying parser, I/O and upstream causes are retained through `Error::source()`.

## Check regional catalogs and external updates

[Review the startup language and catalog changes](migration-0.3.0.md#check-the-startup-language)
even for a full existing translation tree. Check automatic parents and source
comments before rebuilding and exporting complete files.
