# Loading translations in a Rust application

Start with the [README setup](../README.md#setup). Each recipe replaces
`src/main.rs`. Keep the same `build.rs` and Cargo metadata. Only the regional
menu replaces the English and Spanish catalogs. Run `cargo run` from the
application directory after choosing a recipe.

The build script generates types and checks the source files. Runtime code then
chooses which translations to load and when to drop them. Calling a message
accessor never opens a file or loads another module.

| What you want | Entry point |
| --- | --- |
| Partial translations and independently delivered updates | [Prepare a regional menu](#prepare-a-regional-menu) |
| Small application with no runtime files | [Explicit embedding](#embed-one-module) or the README's whole-language example |
| A runtime directory described by TOML | [File manifest](#read-files-through-a-manifest) |
| Bytes from your own file/archive/network code | [One module from bytes](#load-one-module-from-bytes) |
| A complete language from your own source | [Logical path/text pairs](#load-a-complete-language-from-pairs) |
| Every compiled language in memory | [All-language loading](#load-every-language) |
| Large data set, modules loaded only when needed | [Explicit lazy loading](#load-and-release-a-module-on-demand) |
| Check a translation without keeping a catalog | [Validation](#validate-without-keeping-a-catalog) |
| A setup or loading error | [Troubleshooting](../README.md#troubleshooting) |

## Read files through a manifest

First replace only the `fluent_typed_codegen` entry under `[dependencies]` with:

```toml
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["runtime", "manifest"] }
```

Keep the `[build-dependencies]` entry unchanged. The `manifest` feature enables
TOML parsing in the application; enabling `build` in the build script does not
enable runtime TOML parsing.

The README catalogs already contain complete modules. With partial inputs,
point the file manifest at the [exported tree](#export-and-load-the-menu).
Runtime constructors read a single ready file per module and locale.

Use this `src/main.rs` for the README catalogs.

```rust
use fluent_typed_codegen::LocalizationManifest;

fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = LocalizationManifest::from_file(texts::CATALOG_PATH)?;
    let hud = texts::presentation::Hud::from_manifest(texts::Locale::En, &manifest)?;
    println!("{}", hud.msg_greeting("Ada"));
    Ok(())
}
```

`from_file` reads the TOML and creates a `LocalizationManifest`, a description of
the source. It does not read any FTL or create a translation catalog. The next
line reads, validates and parses only `en/presentation/hud.ftl`.

To load a complete language instead, replace the `hud` and `println!` lines with:

```rust
let translations = texts::Translations::from_manifest(texts::Locale::En, &manifest)?;
println!("{}", translations.presentation().hud().msg_greeting("Ada"));
```

`CATALOG_PATH` retains the package-relative build setting. This recipe runs from
the consuming package directory. Paths passed to `from_file` are relative to the
process's current directory,
not the executable. Ship the TOML and translation tree together and pass their
installed location in a packaged application. The runtime directory may differ
from the build-time `catalog` location; module paths and compiled contracts must
still match. File reads here are synchronous. Your application owns any async I/O.

If you already have the TOML text, `LocalizationManifest::parse(text, origin)`
creates the same contract without I/O. `origin` is the manifest's file path,
including its filename, so relative translation paths resolve beside it.

## Load one module from bytes

This recipe needs no `manifest` feature. Replace the file read with your own
download, decryption or decompression step when needed; pass readable FTL bytes
to the constructor.

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("assets/localizations/translations/en/presentation/hud.ftl")?;
    let hud = texts::presentation::Hud::new(texts::Locale::En, bytes)?;
    println!("{}", hud.msg_greeting("Ada"));
    Ok(())
}
```

`new` moves the acquired buffer into the Fluent resource without an extra
full-source copy. Validation and parsing still allocate; this is not allocation-free
parsing. Use `new(locale, bytes.as_slice())` when retaining a buffer; the slice is copied.
Other FTL modules remain unloaded.

## Load a complete language from pairs

This recipe also needs no `manifest` feature. The setup has one FTL file per
language, so one pair is its complete module set:

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = std::fs::read_to_string("assets/localizations/translations/en/presentation/hud.ftl")?;
    let translations = texts::Translations::from_modules(
        texts::Locale::En,
        &[(texts::presentation::Hud::PATH, source.as_str())],
    )?;
    drop(source);
    println!("{}", translations.presentation().hud().msg_greeting("Ada"));
    Ok(())
}
```

For a larger schema, add one `(logical_path, FTL_text)` pair for each module of
that language. Keys look like `presentation/hud.ftl`, without an `en/` prefix.
Missing, duplicate and unknown modules produce errors. Input order does not matter.

## Load every language

`load_all` accepts `(locale, logical_path, FTL_text)` triples and returns a
`HashMap<Locale, Translations>`. Supply the complete module set for **every
compiled locale**. For the README's English/Spanish setup:

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let english = std::fs::read_to_string("assets/localizations/translations/en/presentation/hud.ftl")?;
    let spanish = std::fs::read_to_string("assets/localizations/translations/es/presentation/hud.ftl")?;
    let languages = texts::Translations::load_all(&[
        (texts::Locale::En, texts::presentation::Hud::PATH, english.as_str()),
        (texts::Locale::Es, texts::presentation::Hud::PATH, spanish.as_str()),
    ])?;

    for locale in [texts::Locale::En, texts::Locale::Es] {
        let translations = &languages[&locale];
        println!("{}", translations.presentation().hud().msg_greeting("Ada"));
    }

    Ok(())
}
```

This keeps both languages parsed in memory. Use a single leaf or a single
language instead when retaining the entire set is too expensive.

## Embed one module

Embedding needs no `manifest` feature and performs no runtime filesystem reads.
The macro uses the manifest already processed by `build.rs`; it takes no runtime
path or `LocalizationManifest` value.

Use generator 0.4.0 in both normal and build dependencies for this recipe.

```rust
fluent_typed_codegen::translations!(pub mod texts);

texts::embed_manifest! {
    const HUD = presentation::Hud;
}

fn main() -> Result<(), texts::LoadError> {
    let hud = texts::presentation::Hud::from_manifest(texts::Locale::Es, &HUD)?;
    println!("{}", hud.msg_greeting("Ada"));
    Ok(())
}
```

The selector includes that leaf's prepared bytes in **all compiled languages**. Only
Spanish is parsed here. Use `texts::embed_manifest!()` to include every leaf and
language. Inside the declaration block, `Presentation` selects its descendant
leaves and `Translations` selects the whole tree. Each constant has type
`LocalizationManifest` and can be exported from a private localization module.

The macro accepts only an empty invocation or a block of constant declarations.
Selectors are original schema paths relative to the generated tree, not imported
aliases. `use texts::presentation::Hud as HudTexts` still works for constructing
the catalog: `HudTexts::from_manifest(locale, &HUD)`.

Without a macro invocation, the generated schema embeds no FTL payload, even in
debug builds without optimization, LTO or linker dead-code removal. Selecting a
leaf expands includes only for that leaf; siblings need not exist when compiling
the prepared schema. The earlier build-script generation still needs the schema's
source files.

Macro expansion happens during compilation, even inside `if false`. Dropping
`hud` releases its parsed data when no clones remain; embedded static bytes stay
in the executable. Embedding cannot make a large translation payload disappear
on unload. The macro is available only inside the crate declaring `translations!`.

## Load and release a module on demand

With the generated API, lazy loading means your application calls a constructor
when a module is needed. There is no background loader or special `Lazy` type.
The example below uses the `manifest` dependency feature from the file recipe.

```rust
use fluent_typed_codegen::LocalizationManifest;
use texts::{Locale, presentation::Hud};

fluent_typed_codegen::translations!(pub mod texts);

struct Screen {
    manifest: LocalizationManifest,
    locale: Locale,
    hud: Option<Hud>,
}

impl Screen {
    fn open(&mut self) -> Result<(), texts::LoadError> {
        if self.hud.is_none() {
            self.hud = Some(Hud::from_manifest(self.locale, &self.manifest)?);
        }

        Ok(())
    }

    fn close(&mut self) {
        self.hud = None;
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut screen = Screen {
        manifest: LocalizationManifest::from_file("assets/localizations/localization.toml")?,
        locale: Locale::En,
        hud: None,
    };

    // No FTL has been read yet.
    screen.open()?;

    if let Some(hud) = &screen.hud {
        println!("{}", hud.msg_greeting("Ada"));
    }

    screen.close();
    assert!(screen.hud.is_none());
    Ok(())
}
```

Keep optional leaves in application state and apply the same pattern to each
screen or task. A complete `Translations` value retains all of its modules, so
do not retain one when you want independent module lifetimes. Clones share parsed
resources: dropping your last clone releases them. A cache owned by the application
may keep them alive longer. For a locale switch, construct the replacement leaf
with the new locale before replacing the current one if you want to keep the
current text on failure. There is no automatic fallback or eviction policy.

## Validate without keeping a catalog

Validation is useful for checking a downloaded translation pack before saving
it. It still parses the input and uses temporary memory. This recipe needs no
`manifest` feature:

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("assets/localizations/translations/en/presentation/hud.ftl")?;
    texts::presentation::Hud::validate(&bytes)?;
    println!("The HUD translation matches the compiled contract.");
    Ok(())
}
```

For a complete language, `Translations::validate_modules(&pairs)` also checks
the module inventory. Ordinary `new`, `from_modules`, `load_all` and
`from_manifest` already validate; do not add a separate validation call before
them unless you need that separate result. It would parse the input again.

If your application deliberately skips contract checks, use `new_unchecked`,
`from_modules_unchecked` or `load_all_unchecked`. These are safe Rust methods;
they still parse Fluent, and whole-language methods still require the exact
module inventory. Incompatible messages may later fail to format or cause an
accessor to panic. Manifest constructors always validate; to skip those checks,
use `manifest.read(...)` and the corresponding unchecked byte constructor.

## Choose storage separately from the schema

`MODULES` describes compiled `(locale, logical_path)` entries. It contains no
translation bytes. `Hud::PATH` is the logical path of that generated leaf.
These values help your own loader find entries in a cache, archive or service.

`LocalizationManifest::config()`, `file_path()` and `embedded_modules()` expose
the source contract. `read(locale, path)` returns readable bytes;
`read_modules(locale, paths)` reads exactly the paths requested. They do not parse
FTL. Use your own transport for encrypted, compressed or remote content; there
is no decompressor callback or built-in archive/network protocol.

## Prepare a regional menu

Start a separate copy of the [README application](../README.md#setup). Keep
its Cargo dependencies, metadata and `build.rs`. Replace the example catalogs
with the four files below. Work from the application directory.

**`assets/localizations/localization.toml`**

```toml
source-language = "en"
default-language = "ru"
translations-directory = "ftl"

[locales.ru-KZ]
parent = "ru"
```

**`assets/localizations/ftl/en/menu.ftl`**

```ftl
# Public product name
# @translate=no
product = Orbit
play = Play
    .tooltip = Start
quit = Quit
# $name (String) - Player name
welcome = Welcome, { $name }!
-berry = mulberry
harvest = Harvest: { -berry }
```

**`assets/localizations/ftl/ru/menu.ftl`**

```ftl
play = Играть
    .tooltip = Запустить
quit = Выход
welcome = Привет, { $name }!
-berry = шелковица
harvest = Урожай: { -berry }
```

**`assets/localizations/ftl/ru-KZ/menu.ftl`**

```ftl
play = Начать
    .tooltip = Открыть
-berry = тутовник
```

A locale declared only in TOML also gets a `Locale` variant. For example,
with the last file absent, `ru-KZ` would take both parts of `play` from
`ru`. An explicitly defined message always replaces the entire message.
Removing only `.tooltip` is an [error you can reproduce](errors.md#repair-a-regional-menu).

### Inspect the result

Build the **experimental** command from the generator checkout in a shell
with Cargo installed. These commands select a target directory and put
the binary on this shell's `PATH`. The command syntax can change.

```sh
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --locked --features cli --bin cargo-fluent-codegen
export PATH="$CARGO_TARGET_DIR/debug:$PATH"
cargo fluent-codegen --version
```

Return to the application directory. The first command checks the entire
catalog. The next two explain the selected locale.

```sh
cargo fluent-codegen check
cargo fluent-codegen origins --locale ru-KZ --key quit
cargo fluent-codegen summary --locale ru-KZ
```

The `quit` result points to `ru/menu.ftl` and shows the chain
`ru-KZ -> ru`. The summary counts five messages. The attribute and the term
do not increase the total.

| Message | Origin | Result in `ru-KZ` |
| --- | --- | --- |
| `product` | Original from `en` | Orbit |
| `play` and `.tooltip` | Local | Начать, Открыть |
| `quit` | Inherited from `ru` | Выход |
| `welcome` | Inherited from `ru` | Привет, Ada! |
| `harvest` | Inherited from `ru` | Урожай: тутовник |

Fluent resolves the inherited reference to `-berry` using the local term.
An override can change grammatical gender or case. For example, replacing
`-fruit = груша` with `-fruit = яблоко` in an inherited `Спелая { -fruit }`
requires changing the whole message to `Спелое { -fruit }` as well.
Structural checks cannot catch that agreement error.

### Choose the parent

Put root settings before the first TOML table. Each `[locales.<tag>]`
table can specify a direct `parent` and an `inheritance` mode.

| Mode | Where missing ordinary translations come from | Automatic parent for others |
| --- | --- | --- |
| `automatic` (default) | Explicit parent if set, otherwise the first eligible catalog in the [ICU4X fallback chain](https://docs.rs/icu_locale_fallback/2.3.0/icu_locale_fallback/struct.LocaleFallbacker.html) | Yes |
| `root` | No parent. Specifying one is an error. | Yes |
| `explicit` | Only an explicit parent, if any | No. A child can name it explicitly. |

Removing the explicit `parent` from the menu example still allows automatic
selection of `ru`. To require complete independent translations, use
`inheritance = "root"` on that locale. The exception for excluded entries
still applies. Neither `default-language` nor the active application language
chooses the parent.

Automatic selection uses ICU4X defaults and the available catalogs. For
example, `es-MX` may inherit from `es-419` before `es`, and `hi-Latn` can
reach `en-IN`. Results can change with ICU data. Missing directories in a
partial snapshot can change them too. Pin `parent` to keep a specific link.
A missing explicit parent, a self-reference or a cycle fails validation.

For example, with complete Spanish and Latin American Spanish catalogs,
use the following settings to let Mexico inherit from `es-419` while other
locales skip it during automatic selection.

```toml
[locales.es-419]
inheritance = "explicit"

[locales.es-MX]
parent = "es-419"
```

### Control translation per entry

Place one directive per line in a single-`#` comment directly above the
source-language message or term. The following independent examples show the three
directives. The generator reads these rules only in the source language.

```ftl
# @translate=no
product = Orbit

# @localeFilterList=|ru,ja|
label = Orbit

# @localeFilterType=exclude
# @localeFilterList=es-MX
title = The Long Way Home
```

- With no directive or `@translate=yes`, an ordinary translation is required.
  Missing entries follow parents to the nearest explicit definition.
- `@translate=no` excludes every target. A missing excluded entry takes
  the source template directly, even if a parent has a translation.
- `include` is the default filter type. Here `label` requires an ordinary
  translation for Russian and Japanese ranges, including `ru-KZ`.
  `exclude` reverses the test. Here `es-MX` can omit `title` for the English
  original. Wrap comma-separated lists in vertical bars.
- [RFC 4647 extended filtering](https://www.rfc-editor.org/rfc/rfc4647.html#section-3.3.2)
  compares ranges with the **target tag**. The range `es-419` does not
  match `es-MX`, even when it supplies that locale's parent.

An explicit valid translation always wins. A different excluded translation
produces a warning at its definition. A copy equal to the original is quiet.
Descendants can inherit explicit copies. An original inserted by a parent's
filter applies only to that parent. The source language supplies ordinary
translations only when its own definition lies on the chosen parent chain.

Consider a term for a recurring product name. For example, with
`# @translate=no` directly above `-brand = Orbit`, translators can localize
`welcome = Welcome to { -brand }!` and keep the name as written.

Rules on referenced entries apply independently. Every local term stays in
the module. Missing terms come from a parent or the original only when a
retained definition needs them, including through attributes or other terms.
All retained terms are checked for broken references and cycles. A message
and term in the same module must use distinct identifiers.

Try adding `quit = Выход` to the regional file. Run
`cargo fluent-codegen copies --key quit` and repeat the summary. It now has
two local, two inherited and one original message. A copy pins the wording
against future parent changes. Review the listed dependents and terms before
removing it. Restore the original example for the remaining steps.

An excluded template still runs in the target locale. If instead the whole
English greeting is excluded and the translation supplies a Russian
`-brand = Орбита`, English `Welcome to { -brand }!` produces
`Welcome to Орбита!`. For the following English template the Russian plural rules
select `one` for 21, giving `21 item`. The examples omit Fluent isolation
marks.

```ftl
# $n (Number) - Item count
# @translate=no
count = { $n ->
    [one] { $n } item
   *[other] { $n } items
}
```

References and selectors alone do not trigger a translation warning.
In this case fluent-typed can warn about the copied `$n` annotation
in the prepared Russian file. It uses the original annotation for typing.
Keep it in the source and leave the staged files untouched.

### Export and load the menu

From the application directory, supply a **new or empty** destination outside
the source and build directories.

```sh
cargo fluent-codegen export --destination delivery/ftl
```

The export contains `en/menu.ftl`, `ru/menu.ftl` and `ru-KZ/menu.ftl` under
`delivery/ftl`. Only complete FTL files are exported. The regional file keeps
the product comment and omits the processed `@translate` line. Each file
matches the corresponding embedded bytes. To use a file manifest, put a copy
of the TOML at `delivery/localization.toml` and pass that path to
`LocalizationManifest::from_file` with the `manifest` feature enabled.

For a direct comparison, replace `src/main.rs` with the following program.
It uses the normal `runtime` feature alone.

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("delivery/ftl/ru-KZ/menu.ftl")?;
    let embedded = texts::embed_manifest!();
    assert_eq!(embedded.read("ru-KZ", "menu.ftl")?.as_ref(), bytes.as_slice());
    let menu = texts::Menu::new(texts::Locale::RuKz, bytes)?;
    println!("{}", menu.msg_product());
    println!("{} — {}", menu.msg_play(), menu.msg_play_tooltip());
    println!("{}", menu.msg_quit());
    println!("{}", menu.msg_welcome("Ada"));
    println!("{}", menu.msg_harvest());
    Ok(())
}
```

Run `cargo run` and compare the five lines with the table above. The `Menu`
constructor works with just the regional bytes. Removing its parent files
from **delivery** has no effect. A missing regional file fails the read.
If a parent changes, export again to a fresh directory and deliver every
changed regional file together. Rebuild the executable to change embedded
bytes. The comparison above deliberately checks one revision.

### Check updates with an existing build

Save a verifier alongside each deployed build. For this single-module
catalog, put the following in `src/bin/verify.rs` and run
`cargo build --bin verify` **before** changing the input catalog.

```rust
fluent_typed_codegen::translations!(mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).expect("pass a complete menu file");
    let source = std::fs::read_to_string(path)?;
    texts::Translations::validate_modules(&[("menu.ftl", source.as_str())])?;
    Ok(())
}
```

Keep the resulting executable. Run that same binary against each candidate
file. In the shell used above, the command is

```sh
"$CARGO_TARGET_DIR/debug/verify" delivery/ftl/ru-KZ/menu.ftl
```

An edit to `quit` alone passes. For a second test, rename `$name` to
`$player` in the English annotation and both the English and Russian
messages. Export to a fresh directory. A rebuilt application accepts the
new files, but the saved verifier rejects the regional `welcome` contract.
With more modules, supply all paths for a locale or use
`texts::Menu::validate(&bytes)` to check a single file. Select the locales
and consistent revision in your delivery process. Keep the normal checked
loader in the application.

The [diagnostic walkthrough](errors.md#repair-a-regional-menu) shows how to
hand one source file to a translator and verify the returned edit.
