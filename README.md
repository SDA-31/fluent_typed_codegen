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
[Minimal example](examples/minimal/README.md) · [Regional menu](examples/regional-menu/README.md) ·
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

Add these entries to `Cargo.toml`, reusing any existing sections.

```toml
[build-dependencies]
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["build"] }

[dependencies]
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["runtime"] }

[package.metadata.localization]
catalog = "assets/localizations/localization.toml"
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

Use [`# @translate=no`](docs/translation-rules.md#keep-the-original) to keep
the original wording when a translation is missing. To apply this rule only
to certain languages, use [`@localeFilterType` and `@localeFilterList`](docs/translation-rules.md#choose-languages).

## Cargo CLI

The optional [`cargo fluent-codegen` command](docs/cli.md) checks catalogs,
traces a message to its source file and exports complete translations.
Translators can [check files without Cargo](docs/cli.md#check-without-cargo).

## Loading translations

The [Get Started](#get-started) application embeds every language and
parses only the one you select.
You can also [embed one module](docs/runtime-loading.md#embed-one-module),
[read files at runtime](docs/runtime-loading.md#read-files-through-a-manifest) or
[load a translation pack](docs/catalogs.md#external-storage-and-translation-packs).
For regional updates, [export complete files](docs/cli.md#export-complete-files)
before delivery. Calling a message method never starts a file read.

## Numbers, plurals and RTL

The generator preserves upstream Fluent argument types and select expressions;
it does not format numbers or choose plural categories. Native numeric arguments
remain available through the accessors generated by **fluent-typed**.

For localized numbers, percentages, currencies and dates, it's recommended to use
a dedicated library, such as [ICU](https://unicode-org.github.io/icu/userguide/format_parse/)
or its Rust-oriented [ICU4X components](https://docs.rs/icu/). Their APIs and
available features differ; check the selected component's stability and input
semantics. Formatting is application work, not a generator feature.

For exact decimal text, use
[ICU4X DecimalFormatter](https://docs.rs/icu_decimal/latest/icu_decimal/struct.DecimalFormatter.html).
When grammar must follow the same visible precision, apply rounding once, format
that Decimal and pass it to
[ICU4X PluralRules](https://docs.rs/icu_plurals/latest/icu_plurals/struct.PluralRules.html).
Map the resulting category to a CLDR keyword. Declare both arguments as strings
in the source-language FTL:

```ftl
# $plural (String) - ICU plural category for the displayed number.
# $value (String) - Number formatted for the active locale.
remaining = { $plural ->
    [one] { $value } item left
   *[other] { $value } items left
    }
```

The source message uses `$plural` first to select a branch and `$value`
second to display the number. The generated method follows that order.
For example, `msg_remaining("one", "1")` displays `1 item left` in English.
The comments specify types and descriptions. Reordering them leaves the
signature unchanged.

The application supplies its own number formatters. Number formatting
requires no generator feature or generated numeric type.
Validate ICU's documented operand limits for unconstrained input precision.

### ICU example

These snippets use the [runnable example](examples/minimal/src/main.rs),
which includes a [Russian catalog](examples/minimal/assets/localizations/ru/numbers.ftl)
and a `plural_key` helper. The example calls the generator `l10n` in Cargo.
It adds the following ICU dependencies to the application.

```toml
icu_decimal = { version = "2.4", features = ["alloc"] }
icu_locale_core = "2.4"
icu_plurals = "2.4"
```

Create the catalog and reusable formatters once for the selected locale:

```rust
let translations = texts::Translations::from_manifest(texts::Locale::Ru, &texts::embed_manifest!())?;
let language: icu_locale_core::Locale = translations.locale().as_ref().parse()?;
let formatter = icu_decimal::DecimalFormatter::try_new((&language).into(), Default::default())?;
let rules = icu_plurals::PluralRules::try_new_cardinal((&language).into())?;
```

Then format a number and pass it to the generated message:

```rust
let amount = icu_decimal::input::Decimal::from(22);
let plural = plural_key(rules.category_for(&amount));
let value = formatter.format_to_string(&amount);
let label = translations.numbers().msg_remaining(plural, value);
```

For the example's Russian translation, `label` contains `Осталось 22 предмета`
(with Fluent's isolation marks around the number).
[`plural_key`](examples/minimal/src/main.rs) is the example's small enum-to-keyword
match (`One` → `"one"`, `Few` → `"few"`, etc.), not a generator API or another
plural-rule implementation. The [tests](examples/minimal/tests/unit/catalog.rs) also cover
`1` versus visible `1.0` and native Fluent selectors.

The catalog and formatters can be kept in application state and reused across
messages. When the language changes, select the matching catalog and formatters
together and recompute the strings. Changes to values or formatting settings
also require fresh text. The application decides when to recompute strings and
how to use them.

### Selector and rendering boundaries

With a String selector, Fluent matches literal keys such as `[one]` or `[few]`;
it does not recompute a numeric plural rule. Each translation can use its own
category branches. An unmatched string selects the starred default branch.
Numeric exact matches such as `[1]` require a native numeric selector instead.
Use separate messages for domain states such as an empty inventory when appropriate.

Keep the formatter's language aligned with the loaded translation snapshot.
Arabic digits and plural rules are distinct from right-to-left presentation:
Fluent handles interpolation isolation, while the application's text renderer
owns bidi layout, shaping and fonts. This generator does not reverse strings or
implement a rendering engine.

## Troubleshooting

If `translations!` cannot find `translations.rs`, check the first error from
`build.rs`. For a missing or unexpected translation, [inspect its origin](docs/cli.md#find-the-source-of-a-message)
and [repair the source file](examples/regional-menu/README.md#repair-a-broken-translation).
See [Troubleshooting](docs/troubleshooting.md) for other build and loading errors.

## Framework extensions

Use [framework extensions](docs/build.md#framework-extensions) to generate
registration code or attach framework traits to catalog types. The application
can still use the [generated catalog API](docs/catalogs.md) directly.

## License

[MIT](LICENSE). This license covers the generator repository, not a consuming
application or its translation assets. Third-party dependencies retain their
respective licenses.
