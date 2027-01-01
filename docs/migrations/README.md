# Migration Guide

Apply the common changes below, then check the [steps for your current version](#earlier-releases).

## Update a generated catalog

1. In `[package.metadata.localization]`, rename `catalog` to `manifest`.
   Keep the path relative to the package. The old key fails the build, even
   when both keys point to the same file. In a custom tool, rename
   `Settings::catalog` to `Settings::manifest`. Keep `Settings::from_manifest`.
2. In `build.rs`, keep `build()` for an exit code or replace `from_cargo()`
   with `try_build()` for a result. For per-build overrides, see the
   [build guide](../build.md).
3. Rename `CATALOG_PATH` and `CATALOG_CONFIG` to `MANIFEST_PATH` and
   `MANIFEST_CONFIG`. Rename `LANGUAGES_DIRECTORY` and
   `CatalogConfig::languages_directory` to `TRANSLATIONS_DIRECTORY` and
   `CatalogConfig::translations_directory`. The manifest text is the
   original input. The generated constants reflect the build overrides.
4. Keep `runtime` on your application dependency and `build` on the
   build dependency. Enable `manifest` in the application only to parse TOML.
   Load external modules with `LocalizationManifest::from_config` and
   `Translations::from_manifest`, or use `texts::embed_manifest!()` for
   embedded modules. Regenerate the Rust API when upgrading the generator.
5. For a framework extension, replace `build_with(&adapter)` with
   `build_with_extension(CatalogBuildOptions::default(), &adapter)`.
   Replace `from_cargo_with` with `try_build_with_extension` in the same way.
   Rename `generate_with` to `generate_with_extension` and keep its arguments.
   Plain `generate` still works.

## Update error handling

Replace `LoadError::Module { locale, path, message }` with
`LoadError::Module { locale, path, source }`. The locale and path are
unchanged. Use `eprintln!("{error}")` to log the full error or inspect
`source` as a `ModuleLoadError`. For example, `error.utf8_error()` returns
the encoding diagnostic. Its `valid_up_to()` gives the byte offset without
parsing the log. See [typed causes](../errors.md#inspect-a-module-error) for schema and Fluent failures.

## Handle external languages and older files

Add a `Locale::Custom(tag)` arm to exhaustive matches. Parsing `"EN"`
selects `Locale::En` when English was compiled in. Parsing `"es-ar"` can
now succeed even when the application has no Argentinian Spanish files.
Use `Locale::iter()` for the compiled list and track installed packs in
the application. See the [complete match and loading example](../runtime-loading.md#install-a-language-after-the-build).

Rebuild to change embedded bytes, generated methods or the compiled language
list. An external pack for a new locale can use the existing executable
when its modules match the compiled API. [Export complete files](../cli.md#export-complete-files)
and check them against that executable. New exports record argument types
in [`@arg` comments](../cli.md#argument-types-in-exported-files).

Ordinary constructors still require a complete translation. For an older
file, [`new_partial`](../runtime-loading.md#use-an-older-translation) returns a
restricted view. Its descriptors return `FormatError` from `try_format`.
Full descriptors retain `fluent_typed::L10nError`. A function returning
`Result<_, fluent_typed_codegen::FormatError>` can propagate either error
with `?`.

## Earlier releases

These guides upgrade an existing application to **fluent_typed_codegen 0.4.0**
and fluent-typed 0.11.0. You do not need to install intermediate generator
releases. To test the upgrade from source, follow
[Use a local checkout](../build.md#use-a-local-checkout).

Choose the version you are upgrading from:

| Your current version | Start here |
| --- | --- |
| 0.3.0 | [Startup language, regional catalogs, validation and external delivery](migration-0.3.0.md) |
| 0.2.2 | [Structured accessors, buffer ownership and validation](migration-0.2.2.md) |
| 0.2.0 or 0.2.1 | [Catalog paths, selective embedding and typed errors](migration-0.2.1.md) |
| 0.1.4 | [Explicit sources, checked loading and module catalogs](migration-0.1.4.md) |

Version 0.2.1 only changed the embedded lookup implementation, so applications
using 0.2.0 follow the same guide. All versions before 0.2.2 also need the
[fluent-typed changes](migration-0.2.2.md); the earlier-version guides link
to the relevant steps. All paths include the
[startup language check](migration-0.3.0.md#check-the-startup-language)
and [regional catalog checks](migration-0.3.0.md#review-your-catalogs).

After upgrading, regenerate the catalogs and run the application's translation
tests. Check structured messages, file or embedded loading, and rejection of
invalid external translations when those features are used.

[Get Started](../../README.md#get-started) · [Loading recipes](../runtime-loading.md) ·
[Changelog](../../CHANGELOG.md)
