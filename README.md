# fluent_typed_codegen

[![crates.io](https://img.shields.io/crates/v/fluent_typed_codegen)](https://crates.io/crates/fluent_typed_codegen)
[![docs.rs](https://img.shields.io/docsrs/fluent_typed_codegen)](https://docs.rs/fluent_typed_codegen/latest/fluent_typed_codegen/)
[![CI](https://img.shields.io/github/actions/workflow/status/SDA-31/fluent_typed_codegen/ci.yml?branch=main&label=CI&logo=github)](https://github.com/SDA-31/fluent_typed_codegen/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/crates/msrv/fluent_typed_codegen)](https://crates.io/crates/fluent_typed_codegen)
[![License](https://img.shields.io/crates/l/fluent_typed_codegen)](LICENSE)

Generate a typed Rust API from Fluent translation files. A message named
`greeting` in `presentation/hud.ftl` becomes a Rust method.

```rust
translations.presentation().hud().msg_greeting("Ada")
```

The generator discovers modules, checks translations and prepares a complete
catalog for each locale. [fluent-typed](https://github.com/akesson/fluent-typed)
generates the message methods and handles Fluent formatting. Rust checks the
arguments at each call site.

[Documentation](docs/README.md) · [API reference](https://docs.rs/fluent_typed_codegen/) ·
[Minimal example](examples/minimal/README.md) · [More examples](docs/README.md#run-an-example) ·
[Migration Guide](docs/migrations/README.md) · [Changelog](CHANGELOG.md)

## Contents

- [Get Started](#get-started)
- [Configuration](#configuration)
- [Locale inheritance](#locale-inheritance)
- [Translation rules and locale filters](#translation-rules-and-locale-filters)
- [Cargo CLI](#cargo-cli)
- [Loading translations](#loading-translations)
- [Numbers, plurals and RTL](#numbers-plurals-and-rtl)
- [Troubleshooting](#troubleshooting)
- [Framework extensions](#framework-extensions)
- [License](#license)

<a name="setup"></a>

## Get Started

Build a small application that embeds its translations and loads one language
at a time. The executable runs without separate translation files.

### 1. Create an application

Use Rust 1.95 or newer. For a new application, run the following commands.

```sh
cargo new localization-demo --edition 2024
cd localization-demo
```

In `Cargo.toml`, keep the `[package]` section and replace the empty
`[dependencies]` section with this block.

```toml
[package.metadata.localization]
manifest = "assets/localizations/localization.toml"

[dependencies]
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["runtime"] }

[build-dependencies]
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["build"] }
```

### 2. Run generation from build.rs

Create `build.rs` beside `Cargo.toml`.

```rust
fn main() -> std::process::ExitCode {
    fluent_typed_codegen::build()
}
```

Cargo runs `build.rs` to check the catalogs and generate Rust code.
Returning the exit code lets Cargo stop if generation fails.

### 3. Add the catalogs

Create these files relative to your application's `Cargo.toml`.

```text
assets/localizations/
├── localization.toml
├── en/presentation/hud.ftl
└── es/presentation/hud.ftl
```

**`assets/localizations/localization.toml`**

```toml
translations-directory = "."
source-language = "en"
```

Both settings are required. `"."` tells the generator to look for `en/` and
`es/` beside `localization.toml`. The startup language defaults to `source-language`.
See the [`localization.toml` reference](docs/configuration.md#catalog-settings)
for a complete example, all settings and their defaults.

**`assets/localizations/en/presentation/hud.ftl`**

```ftl
title = Dashboard
# $name (String) - Person to greet.
greeting = Hello, { $name }!
```

**`assets/localizations/es/presentation/hud.ftl`**

```ftl
title = Panel
greeting = ¡Hola, { $name }!
```

Annotate arguments in the source language. The generator discovers languages
and modules from the directory tree.

### 4. Use the generated API

In `src/main.rs`, use `translations!` to include the generated code.
Pass `Locale::default()` to load the configured startup language.

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), texts::LoadError> {
    let manifest = texts::embed_manifest!();
    let translations = texts::Translations::from_manifest(texts::Locale::default(), &manifest)?;
    println!("{}", translations.presentation().hud().msg_greeting("Ada"));
    Ok(())
}
```

Run the application from its directory.

```sh
cargo run
```

The program prints `Hello, Ada!` with invisible isolation marks around the
name. Add `default-language = "es"` to `localization.toml` and run again to
get `¡Hola, Ada!`. Run `cargo check` to generate the API for your editor
without running the application.

For the message key and its arguments, use
[`hud.dsc_greeting()`](docs/catalogs.md#inspect-a-message). To display the
greeting, keep the `msg_greeting` call above.

## Configuration

[`localization.toml`](docs/configuration.md#catalog-settings) tells the
generator where to find the files and which language defines the typed API.
Set `default-language` to start in a different language.

## Locale inheritance

[Mexican Spanish can override just the title](docs/locale-inheritance.md)
and inherit the greeting from Spanish. The build prepares a complete catalog
for each locale. [Run the regional menu](examples/regional-menu/README.md)
to see where each line comes from.

## Translation rules and locale filters

Use [`@translate=no`](docs/translation-rules.md#keep-the-original) to keep the
original wording when a translation is missing. To apply this rule only in
Mexican Spanish, add [`@localeFilterList=es-MX`](docs/translation-rules.md#localefilterlist).
Use [`@localeFilterType=exclude`](docs/translation-rules.md#localefiltertype)
to apply it everywhere else instead.

## Cargo CLI

The optional [`cargo fluent-codegen` command](docs/cli.md) checks catalogs,
traces a message to its source file and exports complete translations.
Translators can [check files without Cargo](docs/cli.md#check-without-cargo)
and [return one source file](examples/regional-menu/README.md#return-one-source-file).

## Loading translations

The [Get Started](#get-started) application embeds every compiled language
and parses only the one you select. You can also [embed one module](docs/runtime-loading.md#embed-one-module)
or [load external FTL files](docs/runtime-loading.md#load-external-ftl-files) with `texts::manifest()`.

To [install a language after the build](docs/runtime-loading.md#install-a-language-after-the-build),
ship [complete files](docs/cli.md#export-complete-files) matching the compiled
messages. Loading checks the whole module by default. To keep compatible
messages from an older file, [opt in to partial loading](docs/runtime-loading.md#use-an-older-translation).

<a name="icu-example"></a>
<a name="selector-and-rendering-boundaries"></a>

## Numbers, plurals and RTL

For localized numbers, it's recommended to use [ICU4X](https://docs.rs/icu/) or
[ICU](https://unicode-org.github.io/icu/userguide/format_parse/).
Format the number in your application and pass it to Fluent as a string.
If the wording depends on the displayed precision, use the same rounded
decimal for formatting and plural selection.

[Run the ICU4X example](examples/icu/README.md#run-the-example) or read
[Numbers, plurals and RTL](docs/formatting.md) for selector rules and text layout.

## Troubleshooting

If `translations!` cannot find `translations.rs`, check the first error from
`build.rs`. For a missing or unexpected translation, [inspect its origin](docs/cli.md#find-the-source-of-a-message)
and [repair the source file](examples/regional-menu/README.md#repair-a-broken-translation).
See [Troubleshooting](docs/troubleshooting.md) for setup problems or
[inspect a module error](docs/errors.md#inspect-a-module-error) to locate a rejected translation.

## Framework extensions

Use [framework extensions](docs/build.md#framework-extensions) to generate
registration code or attach traits to catalog types. The [screen title example](examples/extension/README.md)
finds every title that takes no arguments and generates a shared trait.

## License

[MIT](LICENSE). This license covers the generator repository, not a consuming
application or its translation assets. Third-party dependencies retain their
respective licenses.
