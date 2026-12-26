# fluent_typed_codegen

[![crates.io](https://img.shields.io/crates/v/fluent_typed_codegen)](https://crates.io/crates/fluent_typed_codegen)
[![docs.rs](https://img.shields.io/docsrs/fluent_typed_codegen)](https://docs.rs/fluent_typed_codegen/latest/fluent_typed_codegen/)
[![CI](https://img.shields.io/github/actions/workflow/status/SDA-31/fluent_typed_codegen/ci.yml?branch=main&label=CI&logo=github)](https://github.com/SDA-31/fluent_typed_codegen/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/crates/msrv/fluent_typed_codegen)](https://crates.io/crates/fluent_typed_codegen)
[![License](https://img.shields.io/crates/l/fluent_typed_codegen)](LICENSE)

Generate a typed Rust API from modular Fluent translation files. Write messages
in `.ftl` files, then call them through named Rust scopes:

```rust
translations.presentation().hud().msg_greeting("Ada")
```

Built on [fluent-typed](https://github.com/akesson/fluent-typed), which
generates the typed message accessors and provides Fluent formatting. This crate
adds module discovery and a typed translation tree around that foundation.

Language folders and optional TOML declarations determine the available
locales. File paths determine the Rust scopes. The build script resolves
regional differences and checks the resulting modules. Rust checks the
arguments at each call site.

[API documentation](https://docs.rs/fluent_typed_codegen/) ·
[Loading recipes for this API](docs/loading.md) ·
[Runnable Rust example](examples/minimal/README.md) · [Changelog](CHANGELOG.md)

## Contents

- [Create your first application](#setup)
- [Migration Guide](docs/migrations/README.md)
- [Configure paths and languages](#configuration)
- [Check, export and load a regional menu](docs/loading.md#prepare-a-regional-menu)
- [Call generated messages](#typed-translation-scopes)
- [Load files, bytes or individual modules](docs/loading.md)
- [Use an archive or translation pack](#external-storage-and-translation-packs)
- [Format numbers and plurals](#numbers-plurals-and-rtl)
- [Fix common setup and loading errors](#troubleshooting)
- [Choose dependency features](#features-and-dependency-boundaries)
- [Find generated files and IDE output](#outputs-and-indexing)
- [Write a framework integration](#framework-extensions)
- [Use custom build tooling](#custom-build-tooling)
- [Run repository checks](#continuous-integration)
- [License](#license)

## Setup

Start here for a small application. This path embeds your translations explicitly
and loads one complete language, so running the executable needs no asset setup.
Once it works, the [loading recipes](docs/loading.md) show how to switch to files,
your own buffers or modules loaded on demand.

### 1. Create an application

Use Rust 1.95 or newer. For this walkthrough, start in the directory that
contains your `fluent_typed_codegen` 0.4.0 source checkout. Create the
application alongside it.

```sh
cargo new localization-demo --edition 2024
cd localization-demo
```

Replace its `Cargo.toml` with this complete file. The build dependency
generates the API. The normal dependency includes it and supplies the
manifest type. The local patch selects the same checkout for both.
In a workspace, put the patch in the workspace root and adjust the path.

```toml
[package]
name = "localization-demo"
version = "0.1.0"
edition = "2024"
rust-version = "1.95"

[build-dependencies]
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["build"] }

[dependencies]
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["runtime"] }

[package.metadata.localization]
catalog = "assets/localizations/localization.toml"

[patch.crates-io]
fluent_typed_codegen = { path = "../fluent_typed_codegen" }
```

### 2. Run generation from build.rs

Create `build.rs` beside `Cargo.toml`:

```rust
fn main() -> std::process::ExitCode {
    fluent_typed_codegen::build()
}
```

Generation is an explicit build step. The `translations!` macro used below only
includes its output. `build()` reports readable diagnostics and returns a failing
exit code on errors; return it from `main` so Cargo stops the build.

### 3. Add the catalogs

Create these directories and files inside `localization-demo`:

```text
assets/localizations/
├── localization.toml
└── translations/
    ├── en/presentation/hud.ftl
    └── es/presentation/hud.ftl
```

`assets/localizations/localization.toml`:

```toml
translations-directory = "translations"
source-language = "en"
default-language = "en"
```

`assets/localizations/translations/en/presentation/hud.ftl`:

```ftl
title = Dashboard
# $name (String) - Person to greet.
greeting = Hello, { $name }!
```

`assets/localizations/translations/es/presentation/hud.ftl`:

```ftl
title = Panel
greeting = ¡Hola, { $name }!
```

The source language supplies the argument annotations. Add languages and nested
files using the same layout; no Rust list of languages or modules is needed.

### 4. Use the generated API

In `src/main.rs`:

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), texts::LoadError> {
    let manifest = texts::embed_manifest!();
    let translations = texts::Translations::from_manifest(texts::Locale::En, &manifest)?;
    println!("{}", translations.presentation().hud().msg_greeting("Ada"));
    Ok(())
}
```

Run from the application directory:

```sh
cargo run
```

It prints `Hello, Ada!` (Fluent also adds invisible isolation marks around the
argument). Load `texts::Locale::Es` to use Spanish.
`cargo check` also runs generation, so rust-analyzer can index the API without
running the application. This version explicitly embeds the translation files,
so the executable needs no external files. To load files or only one module at a
time, replace `src/main.rs` with a [loading recipe](docs/loading.md).

For local API documentation matching your dependency version, run
`cargo doc --open`.
For localized numbers and more generated types, see
[examples/minimal](examples/minimal/README.md).

## Configuration

Cargo metadata points to the TOML file that defines the language settings.

| Setting | Location | Meaning |
| --- | --- | --- |
| `catalog` | Cargo package metadata | TOML file relative to the consuming package's `Cargo.toml`; `..` may locate shared sources. |
| `translations-directory` | Catalog TOML | Locale folders relative to this TOML; defaults to `"."`. |
| `source-language` | Catalog TOML | Language defining message keys, references and argument annotations. |
| `default-language` | Catalog TOML | Startup metadata emitted as `DEFAULT_LANGUAGE`. |
| `inheritance` | `[locales.<tag>]` | `automatic` (default), `root` or `explicit`. |
| `parent` | `[locales.<tag>]` | Direct parent locale for missing translations. |

Omit `translations-directory` when `en/`, `es/` and the other locale folders sit
beside the catalog TOML. The legacy `languages-directory` alias is accepted;
specifying both names is an error. The generator does not guess directory names. Hidden directories such as
`.history` are ignored at every level; symbolic links remain unsupported.

The application selects its initial locale. `default-language` records that policy;
`Locale::default()` identifies the **source** language.

The source locale supplies the complete module tree. Each other locale can
provide just the differences. For example, add this table to the end of the
setup TOML to get a Mexican Spanish locale using the Spanish translations.

```toml
[locales.es-MX]
parent = "es"
```

No `es-MX` folder is required. Add
`assets/localizations/translations/es-MX/presentation/hud.ftl` with a new
`title` to override it and keep the Spanish greeting. The build produces a
complete module. At runtime the application can load `es-MX` alone. Missing
ordinary messages without a usable parent are errors.

The [regional menu walkthrough](docs/loading.md#prepare-a-regional-menu)
covers automatic parent selection, the source directives `@translate`,
`@localeFilterType` and `@localeFilterList`, and the experimental
`cargo fluent-codegen` tool. Follow it to find a message's origin, repair
a translation, export standalone files and check updates with an older build.

Unknown top-level fields in Cargo localization metadata and the catalog TOML
are ignored. Locale tables accept only the fields above. Invalid settings,
unsafe paths, extra modules, duplicate keys and incompatible contracts fail
generation. The generator leaves translator files untouched.
Use `fluent_typed_codegen::from_cargo()` for custom `Result`-based build-error handling.
It returns `BuildError`; configuration parsers return `ConfigError`. See
[typed errors](docs/errors.md) for matching variants and preserving error causes.

## Typed translation scopes

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn draw(translations: &texts::Translations) {
    let presentation: &texts::Presentation = translations.presentation();
    let hud: &texts::presentation::Hud = presentation.hud();
    println!("{}", hud.msg_title());
}
```

Folders become snake_case modules and named group types; each FTL file becomes
a PascalCase leaf type. For the setup above:

| Catalog path | Generated type | Accessor |
| --- | --- | --- |
| Whole language | `texts::Translations` | `Translations::from_modules(locale, &modules)?` |
| `presentation/` | `texts::Presentation` | `translations.presentation()` |
| `presentation/hud.ftl` | `texts::presentation::Hud` | `translations.presentation().hud()` |

Leaf types expose upstream message accessors through `Deref`; there is no public
`presentation::hud` module. Additional parameter and structured-result types
appear beside the leaf with its name as a prefix, such as `presentation::HudPrompt`.
Equal keys in different files remain independent and may have different types.
Clones share immutable catalogs through `Arc`.

### Loading and replacing translations

The generated API accepts readable bytes without prescribing storage. These are
the available operations; [complete programs](docs/loading.md) show the inputs:

```rust
let hud = texts::presentation::Hud::new(locale, bytes.as_slice())?;
let unchecked = texts::presentation::Hud::new_unchecked(locale, bytes.as_slice())?;
texts::presentation::Hud::validate(&bytes)?;
let path = texts::presentation::Hud::PATH;
let locale = hud.locale();
```

Both constructors accept `Into<Vec<u8>>`, matching fluent-typed. Pass a fresh
`Vec<u8>` or `String` by value to transfer its allocation into the Fluent resource.
Pass `bytes.as_slice()` when retaining a buffer; the constructor copies that
slice once. `&Vec<u8>` needs this explicit slice conversion. `from_manifest`
automatically consumes file buffers and copies embedded bytes once. Parsing and
validation still allocate their own structures. Generated scopes also implement
`Debug`, so loading results support `unwrap_err()`.

Checked loading validates message keys and attributes, local references
and upstream typed contracts. Terms may vary between translations. See
[known upstream limitations](docs/errors.md#known-upstream-limitations)
for indirect arguments and structured `(Element)` messages.
`new_unchecked` is a **safe** method that skips those compatibility checks; UTF-8
and Fluent parsing still run. Incompatible input may later cause accessor panics
or formatting failures. No constructor retains a borrow of the supplied bytes.
Standalone validation uses temporary allocations; validating then constructing
parses again. Normal checked loading requires no separate validation call.

For complete languages, use `Translations::from_modules(locale, modules)` or
`from_modules_unchecked`. Pairs contain `(logical_path, FTL_text)`. Both reject
missing, duplicate and unknown module paths. `validate_modules(modules)` checks
without retaining a catalog. `load_all` / `load_all_unchecked` accept
`&[(Locale, &str, &str)]` and return `HashMap<Locale, Translations>`; every compiled
locale must have a complete module set.

Errors use the generated `LoadError` enum. Module diagnostics retain logical path
and, for construction, locale. Applications own fallback, caching, publication,
and module lifetime; formatting/accessors never start I/O.

### Explicit file and embedded sources

`LocalizationManifest` is one immutable source contract shared across generated
catalogs. It contains configuration and an origin or static byte references,
never parsed Fluent catalogs or a loaded-state cache. Enable the optional
`manifest` feature on the normal dependency for TOML parsing:

```rust
let manifest = fluent_typed_codegen::LocalizationManifest::from_file(runtime_path)?;
let hud = texts::presentation::Hud::from_manifest(locale, &manifest)?;
let all = texts::Translations::from_manifest(locale, &manifest)?;
```

The [file-loading recipe](docs/loading.md#read-files-through-a-manifest) includes
the exact dependency change and a complete `main`.

`from_file` reads only TOML. The leaf constructor reads only its own module for
one language; the root constructor reads the complete language. `parse(source,
origin)` accepts already obtained TOML without I/O. `config`, `file_path` and
`embedded_modules` allow engines to inspect the contract and use their own loader.
`read(locale, path)` and `read_modules(locale, paths)` expose readable bytes for
inspection without parsing. Runtime paths need not match build-time paths.

Explicit embedding uses a build-prepared recipe; the schema-generation step stays
in `build.rs`. See the
[complete recipe](docs/loading.md#embed-one-module).

```rust
let complete = texts::embed_manifest!();
texts::embed_manifest! {
    pub const HUD = presentation::Hud;
    const PRESENTATION = Presentation;
}
let hud = texts::presentation::Hud::from_manifest(locale, &HUD)?;
```

`embed_manifest!` accepts only an empty invocation or a block declaring constants
of type `LocalizationManifest`. Selectors inside the block are paths relative to
this generated tree, without `texts::`. Ordinary `use` imports and aliases remain
available for catalog construction and resources; they do not change selectors.

No expanded call means no FTL payload is included by this path, including in
unoptimized debug builds; this does not depend on LTO or linker stripping. A macro in
`if false` still expands. The no-argument form includes **all prepared modules and all
languages**; a leaf selector includes that leaf in every language, and a group
includes its descendant leaves. `const ALL = Translations;` inside the block
selects the whole tree. Runtime construction decides what gets parsed, not what
enters the binary. Static embedded bytes outlive dropped parsed catalogs. The generated
macro is crate-local, including inside a `pub mod texts`; a library can expose
its own manifest constant alongside catalog aliases.

Upgrading an existing application? Use the [Migration Guide](docs/migrations/README.md)
to choose the upgrade path from your current version.

### Naming and references

Names normalize to snake_case modules/accessors and PascalCase types. Keywords
use raw identifiers. Ambiguous names and file/directory collisions are rejected.
Local messages, terms and attributes may reference one another in the same file;
missing references and cycles fail. Cross-file references/shared-term imports
are not supported. Existing key prefixes are not rewritten.

## External storage and translation packs

Generated `Translations::from_modules` accepts UTF-8 FTL strings from any storage:
loose files, decoded archive entries, a cache or application-owned buffers. It
does not open files or implement archive formats. For example, after a caller has
collected one complete language in a `BTreeMap<String, String>` named `files`:

```rust
let modules: Vec<_> = files.iter()
    .map(|(path, source)| (path.as_str(), source.as_str()))
    .collect();
let next = texts::Translations::from_modules(locale, &modules)?;
current = next; // Replace only after the complete candidate validates.
```

Keys are paths **below the locale directory**, e.g. `ui/menu.ftl`, not
`en/ui/menu.ftl`, absolute paths or `pack://...` URLs. Input order does not matter;
the returned snapshot owns its parsed data, so callers can release input buffers.
Supply one consistent revision: schema checks cannot detect mixed but individually
compatible prose revisions. The application owns publication and UI updates.

Run the [export step](docs/loading.md#export-and-load-the-menu) and package
the resulting complete FTL files. The generator reads source files at build
time. Runtime loading assumes inheritance and filtering have already run.
A file manifest also needs the TOML with the correct relative directory layout.

`MODULES` records `(locale, relative module path)` without translation data.
`CATALOG_PATH` and `LANGUAGES_DIRECTORY` describe the build-time layout.
Runtime storage addresses and loader roots belong to the application.
Use [a verifier compiled with the deployed build](docs/loading.md#check-updates-with-an-existing-build)
to check a new translation pack against its consumer.

Compatible prose updates need no new executable. Compiled locales, module paths
and typed contracts still require regeneration when changed. There is no implicit
embedded fallback; applications explicitly choose any fallback source.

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
# $value (String) - Already localized number.
# $plural (String) - ICU plural category, such as one or other.
remaining = { $plural ->
    [one] { $value } item left
   *[other] { $value } items left
    }
```

Call `msg_remaining(selector, text)` with the category keyword and formatter's
string, in that generated order. The application supplies its own number formatters.
The generator uses ICU4X fallback data on the build host for parent selection.
Number formatting requires no generator feature or generated numeric type.
Validate ICU's documented operand limits for unconstrained input precision.

### ICU example

The [runnable example](examples/minimal/src/main.rs) combines number formatting
and plural selection. Its ICU dependencies belong to the application:

```toml
icu_decimal = { version = "2.3", features = ["alloc"] }
icu_locale_core = "2.3"
icu_plurals = "2.3"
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
let text = formatter.format_to_string(&amount);
let selector = plural_key(rules.category_for(&amount));
let label = translations.numbers().msg_remaining(selector, text);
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

| Symptom | What to check |
| --- | --- |
| `Hud::new`, `from_manifest` or `embed_manifest!` is missing | Use version 0.4.0 from [Setup](#setup) in **both** Cargo sections. |
| `embed_manifest!` rejects a constant declaration | Use 0.4.0 in both normal and build dependencies. Selectors are relative schema paths, not application aliases. |
| `translations!` cannot find `OUT_DIR` or `translations.rs` | Add the [build.rs](#2-run-generation-from-buildrs) beside the application's Cargo.toml and enable `build` on its build dependency. Resolve any earlier generation error first. |
| `LocalizationManifest::from_file` or `parse` is missing | Enable `manifest` on the **normal** dependency, as in the [file recipe](docs/loading.md#read-files-through-a-manifest). A build dependency's features do not enable runtime APIs. |
| `translations!` asks for `runtime`, or manual output cannot resolve Fluent imports | Enable `runtime` on the **normal** dependency, as in [Setup](#setup). For manual inclusion, import `fluent_typed_codegen::{fluent_syntax, fluent_typed}`. |
| Runtime file loading reports a missing file | Run the recipe from the application directory. In a packaged application, pass the installed TOML path; retain its relative translation layout. The build-time `catalog` setting does not set the runtime working directory. |
| Loading reports missing, duplicate or unexpected modules | Pass each logical path once, without a locale prefix. `from_modules` needs a complete language; use `Hud::new` for just one leaf. |
| `load_all` reports missing languages | Supply every compiled locale. To keep only one language, use `from_modules` or `from_manifest`. |
| `Locale::default()` does not match `default-language` | `Locale::default()` is the source language. Choose the startup locale explicitly; `DEFAULT_LANGUAGE` is emitted metadata. |
| A regional entry is wrong or missing | [Inspect its origin](docs/loading.md#inspect-the-result) and [repair the source file](docs/errors.md#repair-a-regional-menu). |
| A structured accessor fails after checked loading | Review [marker placement and the upstream limitation](docs/errors.md#known-upstream-limitations). |
| An accessor fails after unchecked loading | Use the checked constructor to diagnose the mismatch. Skipping contract checks does not make incompatible messages valid. |

Changes to language folders, module paths or typed message contracts require a
rebuild. Compatible edits to external FTL can be loaded again without rebuilding.
Runtime loading has no automatic watcher, fallback or cross-file term import.
Your application decides when to replace or release each loaded module.

## Features and dependency boundaries

| Feature selection | API and dependencies |
| --- | --- |
| `build` (default) | Discovery, validation, generation and the typed extension API. Use in build-dependencies. |
| `cli` | Enables `build` and the experimental `cargo-fluent-codegen` executable. |
| `runtime` | `translations!` and re-exported fluent-typed 0.10.1 / fluent-syntax 0.12.0, with versions pinned by this crate. Use in normal dependencies with defaults disabled. |
| `default-features = false`, no features | Std-only manifest contracts; zero external dependencies. |
| `manifest` | Runtime TOML parsing and `LocalizationManifest::from_file` / `parse`; no generator or Fluent dependencies. |

The macro declares a module, imports this crate's `fluent_typed` and
`fluent_syntax` re-exports, and includes Cargo output. No direct Fluent
dependencies are needed. Their exact versions are selected together with the
generator and updated in generator releases. The dependency can be renamed,
as the example's `l10n::translations!` demonstrates. It accepts module attributes,
any Rust visibility and an optional trailing semicolon inside the invocation.

Use Cargo resolver 2 or 3 (edition 2024 selects 3 unless a workspace overrides it)
to separate build and normal feature contexts. The normal instance enables only
`runtime`; generator and extension APIs stay behind the host's `build` feature. A
workspace-wide all-features build may enable them in normal targets; verify
runtime isolation with an isolated consumer graph.

Manual inclusion supports custom frontend layouts. With `runtime` enabled,
import `fluent_typed_codegen::{fluent_typed, fluent_syntax}` and
`fluent_typed_codegen as __fluent_codegen` inside the generated module, then
include `concat!(env!("OUT_DIR"), "/translations.rs")`. Framework bridges may
re-export the support crate and Fluent libraries under those aliases.

## Outputs and indexing

All Cargo outputs stay in `OUT_DIR`, respecting the selected profile and target:

| Output | Purpose |
| --- | --- |
| `translations.rs` | `Translations`, `Locale`, groups and file types. |
| `locale_modules.rs` | Build-validated locale/path metadata, with no FTL payload. |
| `validation.rs` | Private checked-loading contract shared with build-time validation. |
| `modules/<FTL path without extension>/translations.{rs,ftl}` | Upstream API and bundle for each file. |
| `prepared/<locale>/<module path>` | Complete FTL used for embedding and generation. |
| `inputs/<inventory hash>/` | Persistent staging inputs for Cargo reruns. |
| `.fluent-typed-codegen.json` | Private record of direct parents and generated files from the last successful run. |

There is no combined root `translations.ftl`. Cargo tracks the catalog,
locale directories and original FTL. Editing a parent can change several
prepared locales. Generation skips writes when bytes match and removes
obsolete prepared, staged and per-module files it can identify from its
previous successful run. Use a dedicated output directory. A failed build
can leave partial output, so always propagate build errors.

## Framework extensions

Implement
[`Extension`](src/extension.rs)
to generate an additional entrypoint with framework traits, attributes or
registration code. The plain tree is always generated unchanged.

| Hook or descriptor | Syntax types |
| --- | --- |
| `root_imports`, `scope_imports` | `Vec<syn::ItemUse>` |
| `type_attributes` | `Vec<syn::Attribute>` |
| `type_declaration` | Annotated `syn::ItemStruct` in, `syn::Item` out |
| `root_items` | `Vec<syn::Item>` |
| `Scope` | `type_path`, typed `accessors`, `logical_path`, and optional leaf `module_path` |

Use `build_with`, `from_cargo_with` or `generate_with` to supply the extension.
The re-exported `syn` provides matching syntax types and `parse_quote!`:

```rust
use fluent_typed_codegen::syn::{Attribute, parse_quote};

fn type_attributes() -> Vec<Attribute> {
    vec![parse_quote!(#[allow(dead_code)])]
}
```

See the linked trait documentation for a complete compiled example. Scope
descriptors follow deterministic preorder; reserved names are checked before output.
Hooks construct trusted syntax, perform no I/O and own their dependency aliases.
Output filenames must be direct `.rs` children and cannot overwrite core outputs.

Generated groups expose a hidden `__from_parts(locale, children...)` integration
hook. It accepts already loaded immediate children, checks their locales and
assembles a complete scope without copying source buffers or reparsing Fluent.

The default `type_declaration` preserves the struct. A wrapper must preserve its
name, visibility, fields and attributes; a runtime-owned item macro can handle
runtime dependency features without moving those decisions into the build script.

Use `quote!` for dynamic syntax. Generated files are parsed by Syn and printed by
`prettyplease` into the output directory; no formatter process changes handwritten
sources. Opaque `Verbatim` nodes are rejected recursively before printing, while
macro token bodies are left to Rust. Syntax validation does not resolve types or
imports: compile a consumer of each extension's emitted API.

## Custom build tooling

`Settings::from_manifest` and `generate(package, output, settings)` support other
build frontends. Choose a tool-owned directory beneath target/.

```sh
# From the generator checkout
# Replace the input path with a package configured as shown in Setup.
cargo run --manifest-path Cargo.toml --example generate -- /path/to/consumer target/localization-example-generated
cargo test --manifest-path Cargo.toml
cargo doc --manifest-path Cargo.toml --no-deps
```

These commands work from a standalone generator checkout. The repository tracks
Cargo.lock, so add `--locked` for reproducible dependency resolution and `--offline`
once dependencies are cached. The target directory is ignored; a consuming
workspace owns its own lockfile.
The [bundled example](examples/minimal/README.md) uses repository-local
paths. For a separate application, follow [Setup](#setup).

Multi-file modules use a `mod.rs` facade with named implementation files and a
local `tests/` directory. Generation scenarios live in `src/generation/tests/`;
manifest, configuration, schema and diagnostics tests stay with their modules.

To inspect or export a catalog independently of your build script, use
[`check` and `export`](docs/errors.md#check-a-catalog-from-rust) with the
`build` feature.

## Continuous integration

[CI workflow](.github/workflows/ci.yml) runs on pushes (including tags), pull
requests and manual dispatch. Branch pushes and PRs changing only `CHANGELOG.md`
are ignored; tags and manual dispatch still run checks. It checks this repository independently:

- Generator/manifest tests, doctests, runtime and macro-only dependency isolation, optional
  parser-only builds, opt-in embedding compilation and the generated consumer on Linux, Windows and macOS with stable Rust.
- The same test suite on Linux with the declared minimum Rust 1.95.0.
- Formatting, Clippy with warnings denied, Rustdoc with build/runtime/std-only features and
  compilation of the packaged archive on Linux.

CI checks nested examples explicitly and uses the tracked standalone lockfiles
with `--locked`; no enclosing application is needed. All platforms exercise
spaced paths, and Unix also covers quoted paths.

Actions are pinned to commit SHAs with `contents: read` permission and no retained
checkout credentials. Tags run checks only; crates.io publication is manual.

## License

[MIT](LICENSE). This license covers the generator repository, not a consuming
application or its translation assets. Third-party dependencies retain their
respective licenses.
