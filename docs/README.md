# fluent_typed_codegen documentation

[Get Started](../README.md#get-started) builds a Rust application with
English and Spanish translations. Upgrading an existing application?
Choose your version in the [Migration Guide](migrations/README.md).

## Write translations

| I want to… | Start here |
| --- | --- |
| Set the catalog path, source or startup language | [`localization.toml` settings](configuration.md#catalog-settings) |
| Translate just the regional differences | [Locale inheritance](locale-inheritance.md) |
| Choose a parent or require complete translations | [`automatic`, `root` and `explicit`](locale-inheritance.md#choose-a-parent) |
| Keep a name or phrase in the original language | [`@translate=no`](translation-rules.md#keep-the-original) |
| Include or exclude languages | [`@localeFilterType`](translation-rules.md#localefiltertype) |
| List languages or match a regional variant | [`@localeFilterList`](translation-rules.md#localefilterlist) |
| Override a tooltip or a term | [Terms and attributes](locale-inheritance.md#terms-and-attributes) |

## Check and deliver translations

- [Cargo CLI reference](cli.md) covers `cargo fluent-codegen` and the standalone executable.
- [Find the source of a message](cli.md#find-the-source-of-a-message) explains why a translation appears.
- [Check a translator's copy](cli.md#check-without-cargo) works without Rust or Cargo.
- [Export complete files](cli.md#export-complete-files) for an application that loads external translations.
- [Read argument types in exported files](cli.md#argument-types-in-exported-files) and resolve incompatible `@arg` comments.
- [Troubleshooting](troubleshooting.md) covers setup errors, warnings and rejected files.

## Use translations in Rust

- [Generated catalog API](catalogs.md) maps files to Rust types and methods.
- [Message descriptors](catalogs.md#inspect-a-message) expose keys, arguments and attributes.
- [Handle a formatting error](catalogs.md#handle-a-formatting-error) with `try_format` when previewing a draft.
- [Inspect a module error](errors.md#inspect-a-module-error) explains how to identify a rejected translation.
- [Runtime loading](runtime-loading.md) covers embedding, files, bytes and loading one module on demand.
- [Install a language after the build](runtime-loading.md#install-a-language-after-the-build) or
  [use compatible messages from an older translation](runtime-loading.md#use-an-older-translation).
- [Numbers, plurals and RTL](formatting.md) explains how to keep displayed numbers and grammar in sync.
- [Known Issues](errors.md#known-issues) covers nested `(Element)` markers and conflicting argument types in message references.
- [Typed errors](errors.md#typed-errors) and [catalog checks in Rust](errors.md#check-a-catalog-from-rust) cover custom error handling.
- [Build configuration and extensions](build.md) covers Cargo features, generated files and framework hooks.
- Browse the [API reference](https://docs.rs/fluent_typed_codegen/) or
  [build it locally](build.md#local-api-reference) with file loading enabled.

## Run an example

- [Minimal greeting](../examples/minimal/README.md) loads one language and calls a typed method.
- [Format numbers and choose plural forms](../examples/icu/README.md) with ICU4X.
- [Place a key inside a prompt](../examples/elements/README.md) with an inline element.
- [Generate a shared screen title API](../examples/extension/README.md) with a build extension.
- [Regional menu](../examples/regional-menu/README.md) shows how five messages come from three files. Try
  [repairing a translation](../examples/regional-menu/README.md#repair-a-broken-translation),
  [returning one file](../examples/regional-menu/README.md#return-one-source-file)
  or [testing an update against an existing build](../examples/regional-menu/README.md#test-an-update-with-the-same-executable).
- [Generate Rust code in a directory you choose](../examples/generate/README.md) and inspect a typed method.
