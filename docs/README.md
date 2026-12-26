# fluent_typed_codegen documentation

[Get Started](../README.md#get-started) builds a small Rust application that
greets a player in English or Spanish. If you already use the generator,
start with the [Migration Guide](migrations/README.md).

## Work with translators

1. [Configure a catalog](configuration.md) and decide which translations a
   regional locale can reuse.
2. [Prepare a regional menu](loading.md#prepare-a-regional-menu) and
   [inspect the result](loading.md#inspect-the-result) to find the file that
   supplies each message.
3. [Export and load the menu](loading.md#export-and-load-the-menu).
   [Check updates with an existing build](loading.md#check-updates-with-an-existing-build)
   before shipping a new translation pack.
4. In a separate copy, [repair a regional menu](errors.md#repair-a-regional-menu)
   and [return one source file](errors.md#return-one-source-file) for review.

## Use translations in Rust

- [Generated catalog API](catalogs.md) maps files to Rust types and methods.
- [Loading translations in a Rust application](loading.md) covers embedding,
  files, archives and loading one module on demand.
- [Numbers, plurals and RTL](../README.md#numbers-plurals-and-rtl) explains
  how to keep displayed numbers and grammar in sync.
- [Troubleshooting](troubleshooting.md) covers setup errors and rejected files.
- [Known Issues](errors.md#known-issues) explains how to avoid panics with
  nested `(Element)` markers and missing methods for indirect arguments.
- [Typed errors](errors.md#typed-errors) shows how to handle failures in Rust.

## Integrate the generator

- [Build configuration and extensions](build.md) covers Cargo features,
  generated files and framework hooks.
- [Check a catalog from Rust](errors.md#check-a-catalog-from-rust) shows how
  to validate and export translations from your own tools.
- Browse the [API reference](https://docs.rs/fluent_typed_codegen/) or run
  `cargo doc --open` in your application for the version you use.
