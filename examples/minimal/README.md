# Minimal typed localization in Rust

This example builds the generator directly from the repository checkout.

A complete Rust application using a generated translation API. The default greeting
and documentation are English; Spanish and Russian translations are included.
The `en/`, `es/` and `ru/` folders sit beside `assets/localizations/localization.toml`,
so the required `translations-directory` is `"."`. All three languages use the
same module paths. Generated files stay in Cargo's `OUT_DIR`.

Start with [main.rs](src/main.rs) for typed calls and ICU formatting, then
[build.rs](build.rs) for the explicit generation step. Regression checks live
separately in [tests/unit/catalog.rs](tests/unit/catalog.rs).

The dependency is deliberately renamed to `l10n` in both Cargo sections.
The paths in this example are relative to this repository.
For your own application, follow [Get Started](../../README.md#get-started).
For file loading or loading one module on demand, use the separate
[loading recipes](../../docs/runtime-loading.md); each provides a complete `main.rs`.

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

Run the example from the root of the generator checkout.

```sh
cargo run --manifest-path examples/minimal/Cargo.toml
cargo test --manifest-path examples/minimal/Cargo.toml
cargo clippy --manifest-path examples/minimal/Cargo.toml --all-targets -- -D warnings
cargo tree --manifest-path examples/minimal/Cargo.toml --edges normal
```

The example's path dependencies keep generation and runtime macros on the same
source revision. Follow the
[embedded recipe](../../docs/runtime-loading.md#embed-one-module) to try leaf/group selection.
Run `cargo doc --open` to inspect API reference pages for that checkout.

The example loads the first HUD with `texts::Locale::default()`.
[localization.toml](assets/localizations/localization.toml) sets
`source-language = "en"` and omits `default-language`, so the first line
is `Status`. Add `default-language = "es"` and run again. The default becomes
`texts::Locale::Es` and the first line changes to `Estado`. The program then
prints a greeting and a pluralized item count in each language. The application uses
[ICU4X DecimalFormatter](https://docs.rs/icu_decimal/latest/icu_decimal/struct.DecimalFormatter.html)
and [PluralRules](https://docs.rs/icu_plurals/latest/icu_plurals/struct.PluralRules.html)
directly. The example owns these formatting dependencies. On the build host
the generator uses ICU4X locale fallback for
[regional catalogs](../../docs/locale-inheritance.md).
Both formatting services receive the same Decimal, preserving its visible
precision. The small `plural_key` match maps ICU's enum to the corresponding
Fluent String selector.
In `numbers.ftl`, `$plural` selects a branch and `$value` displays the
formatted number. Both are strings. Pass them in that order to
`msg_remaining(plural, value)`. The separate `native` message takes a
numeric selector. The test checks `1` versus visible `1.0`, Russian `few` /
`many`, Spanish output and native Fluent exact-number matching. For repeated
rendering, retain the formatter and rules per locale rather than recreate them
per message. Apply any rounding once before passing a value to both services;
respect ICU's documented input/operand limits when accepting arbitrary precision.

## Reusing catalogs and formatters

The [ICU example](../../README.md#icu-example) shows how to create the
formatters once and reuse them for each number. The input is a number
(`Decimal::from(22)`), not a string parsed from localized display text.

The generated `texts::Translations`, `DecimalFormatter` and `PluralRules` can be
kept in application state or cached by locale/options. Together they produce an
ordinary String. When the language changes, switch the catalog and services
together; recompute strings when their values, language or formatting settings
change. The application decides when to do this and how to use the result.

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
