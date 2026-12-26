# Minimal typed localization in Rust

Load embedded translations and display an item count in three languages.
The application uses the generated Rust API and formats numbers with ICU4X.

## Run the example

Run the example from the root of the generator checkout.

```sh
cargo run --manifest-path examples/minimal/Cargo.toml
cargo test --manifest-path examples/minimal/Cargo.toml
cargo clippy --manifest-path examples/minimal/Cargo.toml --all-targets -- -D warnings
cargo tree --manifest-path examples/minimal/Cargo.toml --edges normal
```

The first line is `Status`. In [localization.toml](assets/localizations/localization.toml),
add `default-language = "es"` and run again. The first line changes to
`Estado` because the application loads the HUD with `texts::Locale::default()`.

The program then prints a greeting and a count for each language. For
`22`, the English catalog displays `22 items left` and the Spanish catalog
displays `Quedan 22 elementos`.

## Format an item count

In [main.rs](src/main.rs), the loop loads one catalog at a time. It creates
a decimal formatter and cardinal plural rules for that catalog's locale.
The following lines use the same number for the wording and display.

```rust
let amount = Decimal::from(22);
let plural = plural_key(rules.category_for(&amount));
let value = formatter.format_to_string(&amount);
```

The call `translations.numbers().msg_remaining(plural, value)` supplies
two strings. In [English](assets/localizations/en/numbers.ftl), `"other"`
selects the branch and `"22"` supplies the number. The
[Russian translation](assets/localizations/ru/numbers.ftl) uses `"few"` for
the same amount. The example's `plural_key` helper maps ICU4X categories
to these keywords.

Try changing `22` to `1` and running the app again. The English message
becomes `1 item left`. The [tests](tests/unit/catalog.rs) also cover `1.0`
and native Fluent selectors.

## Reusing catalogs and formatters

For repeated messages, keep the formatter and rules alongside the loaded
catalog. See [Numbers, plurals and RTL](../../docs/formatting.md) for
visible precision, numeric selectors and renderer responsibilities.

## Build configuration

The `en/`, `es/` and `ru/` folders sit beside `localization.toml`, so
`translations-directory` is `"."`. [build.rs](build.rs) generates the Rust
API in Cargo's `OUT_DIR`. [Cargo.toml](Cargo.toml) declares the application's
ICU4X dependencies.

The dependency is deliberately renamed to `l10n` in both Cargo sections.
The paths in this example are relative to this repository.
For your own application, follow [Get Started](../../README.md#get-started).
For other ways to load translations, see the
[loading recipes](../../docs/runtime-loading.md).

```toml
[dependencies]
l10n = { package = "fluent_typed_codegen", path = "../..", default-features = false, features = ["runtime"] }
icu_decimal = { version = "2.4", features = ["alloc"] }
icu_locale_core = "2.4"
icu_plurals = "2.4"

[build-dependencies]
l10n = { package = "fluent_typed_codegen", path = "../..", default-features = false, features = ["build"] }
```

The build script returns `l10n::build()`. Application code declares
`l10n::translations!(pub mod texts);`, declares `EMBEDDED` with `texts::embed_manifest!`,
and constructs a checked language with `Translations::from_manifest`. It then
borrows named translation scopes.
There is no handwritten OUT_DIR path in the consumer. The normal dependency
enables `runtime`, which supplies pinned Fluent libraries through re-exports;
the build instance enables generation. No separate Fluent dependencies are needed.
Typed message accessors and Fluent resolution come from
[fluent-typed](https://github.com/akesson/fluent-typed); this crate adds
module discovery, namespaces and checked leaf/whole-language loading.

## Verification

Tests cover typed parameters, named nested scopes, a Rust-keyword leaf,
structured results named `presentation::HudPrompt` (without a public `hud`
module), inferred results, renamed macro imports, restricted visibility,
forwarded attributes, checked/unchecked leaf loading, strict inventories, all-language
construction, shared ready-leaf assembly and strict external loading.
No source files are modified by running the example.
The test module is loaded only by `cargo test`; it shares the application's small
plural-category helper without exposing a new public example API.

Standalone clones need no sibling checkout or generator patch. The example's
Cargo.lock is tracked; use `--locked`, adding `--offline` once dependencies are
cached. In an enclosing workspace the package can be a member named
`fluent-codegen-example`, using that workspace's lockfile. An all-features workspace
check intentionally enables more than this consumer's normal feature graph.

## License

[MIT](LICENSE), independently of any consuming application.
