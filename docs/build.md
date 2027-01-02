# Build configuration and extensions

Start with the [application setup](../README.md#get-started). Use this reference
to choose Cargo features, inspect generated files or integrate a framework.

- [Features and dependency boundaries](#features-and-dependency-boundaries)
- [Include generated code manually](#include-generated-code-manually)
- [Build two editions](#build-two-editions)
- [Use a local checkout](#use-a-local-checkout)
- [Outputs and indexing](#outputs-and-indexing)
  - [Generate a Rust module in src](#generate-a-rust-module-in-src)
  - [Choose where to write FTL](#choose-where-to-write-ftl)
  - [Group Cargo output](#group-cargo-output)
- [Framework extensions](#framework-extensions)
- [Custom build tooling](#custom-build-tooling)
- [Local API reference](#local-api-reference)
- [Continuous integration](#continuous-integration)

## Features and dependency boundaries

| Feature selection | API and dependencies |
| --- | --- |
| `build` (default) | Discovery, validation, generation and the typed extension API. Use in build-dependencies. |
| `cli` | Enables `build` and the [experimental `cargo-fluent-codegen` executable](cli.md). |
| `runtime` | `translations!` and re-exported fluent-typed 0.11.0 / fluent-syntax 0.12.0, with versions pinned by this crate. Use in normal dependencies with defaults disabled. |
| `default-features = false`, no features | Manifest contracts using only the Rust standard library. |
| `manifest` | Runtime TOML parsing and `LocalizationManifest::from_file` / `parse` without generator or Fluent dependencies. |

For [external FTL files](runtime-loading.md#load-external-ftl-files), `texts::manifest()`
uses the settings compiled by `build.rs`. For embedded files, use `texts::embed_manifest!()`.
Both work with `runtime` alone. Add `manifest` to [read TOML at runtime](runtime-loading.md#read-localizationtoml-at-runtime).

The macro declares a module, imports the runtime and its `fluent_typed`
re-export, and includes Cargo output. For direct access to the syntax tree,
use `fluent_typed_codegen::fluent_syntax`. Both Fluent versions are pinned by
the generator. If you rename the dependency to
`l10n` in both Cargo sections, call `l10n::build()` and `l10n::translations!`.
The macro accepts module attributes, any Rust visibility and an optional
trailing semicolon inside the invocation.

Use Cargo resolver 2 or 3 (edition 2024 selects 3 unless a workspace overrides it)
to separate build and normal feature contexts. The normal instance enables only
`runtime`. Generator and extension APIs stay behind the host's `build` feature. A
workspace-wide all-features build may enable them in normal targets. Verify
runtime isolation with an isolated consumer graph.

## Include generated code manually

For most applications, use `fluent_typed_codegen::translations!(pub mod texts);`.
If a framework needs to declare the module itself, keep the `build.rs` call
and enable `runtime` on the normal dependency with default features disabled.
Replace the macro invocation with this declaration.

```rust
#[allow(dead_code, clippy::derivable_impls, clippy::too_many_arguments)]
pub mod texts {
    use fluent_typed_codegen::fluent_typed;
    use fluent_typed_codegen as __fluent_codegen;

    include!(concat!(env!("OUT_DIR"), "/translations.rs"));
}
```

The generated code uses both imports. A framework can re-export them
under the same names. The attributes cover unused helpers and message
signatures that depend on the catalog.

## Build two editions

Keep the common [manifest](configuration.md) in version control. A regular
build uses `fluent_typed_codegen::build()`. To ship a second edition with
an extra locale, select its translations in the application's `build.rs`.

```rust
use fluent_typed_codegen::{CatalogBuildOptions, build_with_options};

fn main() -> std::process::ExitCode {
    let options = CatalogBuildOptions::default()
        .with_translations_directory("extended")
        .with_startup_language("es-419");

    build_with_options(options)
}
```

The generator looks for `extended/` beside the localization manifest.
It reads annotations from `source-language` and starts the application in
`es-419`. Repeating an option uses its last value. Both editions still need
a valid manifest with `source-language` and `translations-directory`.
Use `try_build()` or `try_build_with_options(options)` to handle a
`BuildError` yourself.

Use `with_prefix("text_")` for message methods and
`with_descriptor_prefix("describe_")` for [descriptor getters](catalogs.md#inspect-a-message).
For `greeting` these options produce `text_greeting` and `describe_greeting`.
The defaults are `msg_` and `dsc_`.

Arguments normally need a declared or inferred type. Calling
`allow_untyped_arguments()` allows generic Fluent values. Invalid type names
and annotations for unknown variables still fail. Keep Unicode isolation
enabled for mixed writing directions unless the renderer supplies its own.
Use `without_bidi_isolation()` to turn it off.

## Use a local checkout

To test a local copy of the generator, keep the dependency entries from
[Get Started](../README.md#get-started). Add this override to the application's
`Cargo.toml`, or to the workspace root manifest if the application is a member.
Adjust the path relative to that manifest.

```toml
[patch.crates-io]
fluent_typed_codegen = { path = "../fluent_typed_codegen" }
```

The checkout's version must match both dependency requirements. Run
`cargo tree --edges normal,build` to check which source Cargo selected.

## Outputs and indexing

By default, `build()` keeps all generated files in Cargo's `OUT_DIR` for
the current profile and target. Use `translations!(mod texts)` to include them.

### Generate a Rust module in src

To review the typed methods in a pull request or open them directly in your
editor, choose a source file in `build.rs`. This follows the
[`fluent-typed` output option](https://docs.rs/fluent-typed/0.11.0/fluent_typed/struct.BuildOptions.html#method.with_output_file_path).

```rust
use fluent_typed_codegen::{CatalogBuildOptions, build_with_options};

fn main() -> std::process::ExitCode {
    let options = CatalogBuildOptions::default().with_output_file_path("src/l10n.rs");
    build_with_options(options)
}
```

Replace the `translations!` declaration in `src/main.rs` or `src/lib.rs` with
a regular module. The attribute keeps rustfmt from reformatting generated code.

```rust
#[rustfmt::skip]
mod l10n;
```

Run `cargo check`. Open `src/l10n.rs` to find the actual accessors, descriptors,
metadata and any framework extension. In a private module, Rust can warn about
unused direct methods such as `msg_greeting`. Calls to `try_format` use a
separate code path, so this warning alone cannot tell you whether a translation
is safe to delete.

The file can be committed. Keep `build.rs`, the manifest and the FTL in your
package. The generated module reads the manifest at compile time and
`embed_manifest!` still uses prepared translations under `OUT_DIR`.
[Cargo recommends keeping build output there](https://doc.rust-lang.org/cargo/reference/build-scripts.html#outputs-of-the-build-script).
Use the default for read-only checkouts or when several builds generate
different APIs from the same checkout.

Choose a dedicated `.rs` file inside the package, outside the translation
directory and `OUT_DIR`. The generator rejects symlinks and existing files
without its header. It skips identical files and replaces generated files
when the output changes. If you change the path, remove the old file yourself.

### Choose where to write FTL

To ship one file per language, pass the re-exported
[`FtlOutputOptions`](https://docs.rs/fluent-typed/0.11.0/fluent_typed/enum.FtlOutputOptions.html)
to `with_ftl_output` in `build.rs`. The Rust module and the FTL can go to
different directories. If you run generation on a worker thread, construct
`CatalogBuildOptions` on that thread. A compressor can capture thread-local
state, so the options implement neither `Send` nor `Sync`.

```rust
use fluent_typed_codegen::{CatalogBuildOptions, FtlOutputOptions, build_with_options};

fn main() -> std::process::ExitCode {
    let options = CatalogBuildOptions::default()
        .with_output_file_path("src/l10n.rs")
        .with_ftl_output(FtlOutputOptions::multi_file("gen"));
    build_with_options(options)
}
```

| Setting | Files for English and Spanish |
| --- | --- |
| `FtlOutputOptions::default()` | `gen/translations.ftl` contains both languages |
| `multi_file("gen")` | `gen/en.ftl` and `gen/es.ftl` |
| `single_file("gen/all.ftl")` | `gen/all.ftl` contains both languages |
| `single_compressed_file("gen/all.bin", compress)` | `gen/all.bin` contains the bytes returned by your compressor |

Each file contains complete translations after inheritance and filtering.
Two modules can both define `title`. The generated code knows the byte range
of each module, so you can read just the HUD from the Spanish file.

```rust
#[rustfmt::skip]
mod l10n;

use l10n::{Locale, presentation::Hud};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("gen/es.ftl")?;
    let locale = Locale::Es;
    let ftl = locale.ftl_bytes(Hud::PATH, &bytes).ok_or("missing HUD")?;
    let hud = Hud::new(locale, ftl)?;
    println!("{}", hud.msg_greeting("Ada"));
    Ok(())
}
```

Ship bundles with the code from the same build. The offsets depend on the
exact bytes, including line endings. For a compressed bundle, decompress
the whole file before calling `ftl_bytes`. For independently editable
modules, use [CLI export](cli.md#export-complete-files) instead.

Use dedicated paths inside your package or an absolute path under Cargo's
`OUT_DIR`. Keep the output outside the input directory. Use a `.ftl`
extension for uncompressed files. Generation replaces changed files and
leaves old destinations alone. These files are optional. The default build and `embed_manifest!`
continue to use individual prepared modules under `OUT_DIR`.

### Group Cargo output

To group build artifacts under `OUT_DIR/app/texts`, set the output directory
in `build.rs`. You can combine this with `with_output_file_path` without
changing the path to the Rust module.

```rust
use fluent_typed_codegen::{CatalogBuildOptions, build_with_options};

fn main() -> std::process::ExitCode {
    let options = CatalogBuildOptions::default().with_output_directory("app/texts");
    build_with_options(options)
}
```

For macro users, `translations!(mod texts)` stays the same. The entry files in `OUT_DIR`
include the selected files, so the [manual declaration](#include-generated-code-manually)
and framework extensions also keep working. The generator tracks these
entry files in `OUT_DIR/.fluent-typed-codegen.json`. Switching directories
leaves previously selected subdirectories intact.

Use a dedicated subdirectory. Absolute paths, `..`, symlinks and names that
overlap the default outputs are rejected. To select the **input** FTL instead,
use [`with_translations_directory`](#build-two-editions). For an explicit
destination outside `OUT_DIR`, see [custom build tooling](#custom-build-tooling).

The paths below are relative to the selected directory.

| Output | Purpose |
| --- | --- |
| `translations.rs` | `Translations`, `Locale`, groups and file types. |
| `locale_modules.rs` | Build-validated locale/path metadata, with no FTL payload. |
| `modules/<FTL path without extension>/translations.{rs,ftl}` | Upstream API and bundle for each file. |
| `prepared/<locale>/<module path>` | Complete FTL used for embedding and generation. |
| `inputs/<inventory hash>/` | Persistent staging inputs for Cargo reruns. |
| `.fluent-typed-codegen.json` | Private record of direct parents and generated files from the last successful run. |

Checked loading uses the shared runtime. The name `validation.rs` is available
to extensions. Only `translations.rs` and `locale_modules.rs` are reserved.

There is no combined root `translations.ftl`. Cargo tracks the catalog,
locale directories and original FTL. Editing a parent can change several
prepared locales. Generation skips writes when bytes match and removes
obsolete prepared, staged and per-module files it can identify from its
previous successful run. Use a dedicated output directory. A failed build
can leave partial output, so always propagate build errors.

## Framework extensions

Implement [`Extension`](../src/extension.rs) to generate a second entry point
with framework traits, attributes or registration code. The plain tree
stays available.

| Hook or descriptor | Syntax types |
| --- | --- |
| `root_imports`, `scope_imports` | `Vec<syn::ItemUse>` |
| `type_attributes` | `Vec<syn::Attribute>` |
| `type_declaration` | Annotated `syn::ItemStruct` in, `syn::Item` out |
| `root_items` | `Vec<syn::Item>` |
| `schema_items` | `&CatalogSchema<'_>` in, `Result<Vec<syn::Item>, Box<dyn std::error::Error>>` out |
| `Scope` | `type_path`, typed `accessors`, `logical_path`, and optional leaf `module_path` |

In the [Get Started](../README.md#get-started) application, replace `build.rs`
with this example. It generates `adapter.rs` alongside `translations.rs`.
Use the generator's `syn` re-export for matching syntax types and `parse_quote!`.

```rust
use fluent_typed_codegen::{Extension, Scope, syn::{Attribute, Item, parse_quote}};

struct Adapter;

impl Extension for Adapter {
    fn filename(&self) -> &str {
        "adapter.rs"
    }

    fn type_attributes(&self) -> Vec<Attribute> {
        vec![parse_quote!(#[allow(dead_code)])]
    }

    fn root_items(&self, scopes: &[Scope]) -> Vec<Item> {
        let count = scopes.len();

        vec![parse_quote!(pub const SCOPE_COUNT: usize = #count;)]
    }
}

fn main() -> std::process::ExitCode {
    fluent_typed_codegen::build_with_extension(Default::default(), &Adapter)
}
```

Run `cargo check` and look for `SCOPE_COUNT` in `OUT_DIR/adapter.rs`.
The application still includes the plain tree through `translations!`.
To compile the adapter instead, use the manual module declaration above
and change `/translations.rs` to `/adapter.rs`.
[Generate a shared screen title API](../examples/extension/README.md) shows
how to use `Extension::schema_items` to inspect method signatures and reject
a missing tooltip before the generator writes the output.

For a custom build frontend, use `try_build_with_extension` or `generate_with_extension`.
Scope descriptors follow deterministic preorder. Use
`scopes.iter().filter(|child| child.is_child_of(parent))` to visit the direct
children of a `&Scope` in that order.

The generator checks reserved names before writing files.
Hooks construct trusted syntax, perform no I/O and own their dependency aliases.
Output filenames must be direct `.rs` children and cannot overwrite core outputs.

Generated groups expose a hidden `__from_parts(locale, children...)` integration
hook. It accepts already loaded immediate children, checks their locales and
assembles a complete scope without copying source buffers or reparsing Fluent.

The default `type_declaration` preserves the struct. A wrapper must preserve its
name, visibility, fields and attributes. A runtime-owned item macro can handle
runtime dependency features without moving those decisions into the build script.

Use `quote!` for dynamic syntax. Generated files are parsed by Syn and printed by
`prettyplease` into the output directory. Handwritten sources stay unchanged. Opaque `Verbatim` nodes are rejected recursively before printing, while
macro token bodies are left to Rust. Syntax validation does not resolve types or
imports. Compile a consumer of each extension's emitted API.

### File paths in generated adapters

The generated `texts::manifest()` calls `LocalizationManifest::from_package`
with the effective configuration and `MANIFEST_PATH`. An extension that already
defines its own root `fn manifest` keeps that function.

Check `path_origin()` before mapping a path to your asset root.
Only `Some(PathOrigin::Package)` needs that conversion.
Both `from_package` and `path_origin` work without the `manifest` feature.

`from_config`, `parse` and `from_file` preserve the caller's address as
`Some(PathOrigin::Explicit)`. Embedded manifests return `None`.
The origin is metadata for the adapter. Direct filesystem reads still use
the path returned by `file_path()`.

## Custom build tooling

If your build tool chooses the output directory, read the package's
`Cargo.toml` with `Settings::from_manifest` and call
`generate(package, output, settings)`. Use a dedicated directory under `target/`.

The [generate example](../examples/generate/README.md) uses the minimal
application's catalogs. It belongs to the generator package and requires
its default `build` feature. Run it from the generator repository root.

```sh
cargo run --locked --example generate -- examples/minimal target/generated
```

To check or export a catalog outside the build script, use the
[Cargo CLI](cli.md) or call [`check` and `export` from Rust](errors.md#check-a-catalog-from-rust)
with the `build` feature.

## Local API reference

From the repository root, build and open the API reference for this checkout.
The `manifest` feature includes the TOML parsing methods shown on docs.rs.

```sh
cargo doc --locked --no-deps --features manifest --open
```

To read it later, open `target/doc/fluent_typed_codegen/index.html`.

## Continuous integration

Run the tests from the repository root.

```sh
cargo test --locked
```

The repository tracks `Cargo.lock`. Add `--offline` once dependencies are cached.
A consuming workspace owns its own lockfile. The
[runnable examples](README.md#run-an-example) use repository-local paths.
For a separate application, follow [Get Started](../README.md#get-started).

Multi-file modules use a `mod.rs` facade with named implementation files and a
local `tests/` directory. Generation scenarios live in `src/generation/tests/`.
Manifest, configuration, schema and diagnostics tests stay with their modules.
The [standalone consumer tests](../tests/consumer/catalog.rs) cover renamed
dependencies, generated types and checked loading across multiple modules.
Run them with `cargo test --locked --manifest-path tests/consumer/Cargo.toml`.

The [CI workflow](../.github/workflows/ci.yml) runs on pushes to `main`, tag
pushes, pull requests and manual dispatch. The workflow skips changes limited
to `CHANGELOG.md` on `main` and pull requests. Tag pushes and manual runs
always trigger checks.

- Generator/manifest tests, doctests, runtime and macro-only dependency isolation, optional
  parser-only builds, opt-in embedding compilation and the generated consumer on Linux, Windows and macOS with stable Rust.
- The same test suite on Linux with the declared minimum Rust 1.95.0.
- Formatting, Clippy with warnings denied, Rustdoc with build/runtime/std-only features and
  compilation of the packaged archive on Linux.

CI checks nested examples explicitly and uses the tracked standalone lockfiles
with `--locked`. No enclosing application is needed. All platforms exercise
spaced paths, and Unix also covers quoted paths.

Actions are pinned to commit SHAs with `contents: read` permission and no retained
checkout credentials. Publishing to crates.io is a separate manual step.
