# Loading translations in a Rust application

Choose how your Rust application loads translations. Ordinary constructors
require complete files. For an older pack, you can explicitly request
[partial loading](#use-an-older-translation) for one module.
Each recipe uses the [Get Started](../README.md#get-started) catalogs
and replaces `src/main.rs`. Keep `build.rs` and Cargo metadata. Run
`cargo run` in the application directory unless a recipe specifies a different command.

Keep `runtime` on the application dependency. The only recipe that adds
`manifest` is [Read `localization.toml` at runtime](#read-localizationtoml-at-runtime).

The build resolves [locale inheritance](locale-inheritance.md) and
[translation rules](translation-rules.md) before your application starts.
Embedding includes those results. For partial source catalogs stored as
external files, [export complete modules](cli.md#export-complete-files)
first. Message accessors never open files or load another module.

| What you want | Entry point |
| --- | --- |
| Small application with no runtime files | [Explicit embedding](#embed-one-module) or the README's whole-language example |
| External files in the layout selected at build time | [Load external FTL files](#load-external-ftl-files) |
| A configuration file supplied with the application | [Read `localization.toml` at runtime](#read-localizationtoml-at-runtime) |
| Bytes from your own file/archive/network code | [One module from bytes](#load-one-module-from-bytes) |
| A language installed after the build | [External language packs](#install-a-language-after-the-build) |
| Compatible messages in an older file | [Partial loading](#use-an-older-translation) |
| A complete language from your own source | [Logical path/text pairs](#load-a-complete-language-from-pairs) |
| Every compiled language in memory | [All-language loading](#load-every-language) |
| Large data set, modules loaded only when needed | [Explicit lazy loading](#load-and-release-a-module-on-demand) |
| Check a translation without keeping a catalog | [Validation](#validate-without-keeping-a-catalog) |
| A custom store or service | [Storage and schema](#choose-storage-separately-from-the-schema) |
| A setup or loading error | [Troubleshooting](troubleshooting.md) |

## Load external FTL files

Use `texts::manifest()` when the files follow the same layout as at build time.
The `runtime` feature from Get Started is enough. Ship the complete FTL files
in their language folders. The installed application needs no TOML file.

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), texts::LoadError> {
    let manifest = texts::manifest();
    let hud = texts::presentation::Hud::from_manifest(texts::Locale::En, &manifest)?;
    println!("{}", hud.msg_greeting("Ada"));
    Ok(())
}
```

`texts::manifest()` uses the settings from the build, including any
[overrides](build.md#build-two-editions). It opens no files. `Hud::from_manifest`
reads and validates just `assets/localizations/en/presentation/hud.ftl`.
To load all English modules, use these two lines in place of the HUD call and its output.

```rust
let translations = texts::Translations::from_manifest(texts::Locale::En, &manifest)?;
println!("{}", translations.presentation().hud().msg_greeting("Ada"));
```

File reads are synchronous. Paths start at the working directory, so run this
example from the package root. To relocate the files, pass your `CatalogConfig`
and a path such as `"data/localization.toml"` to `LocalizationManifest::from_config`.
It resolves `translations-directory` relative to the parent of that path.
The TOML file itself can be absent.

<a name="read-files-through-a-manifest"></a>

## Read `localization.toml` at runtime

Use this option if an installed TOML file determines where to find the FTL
files. Enable the TOML parser on the application dependency in `Cargo.toml`.
Keep `[build-dependencies]` unchanged.

```toml
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["runtime", "manifest"] }
```

In the [external files example](#load-external-ftl-files), change only the line
that creates the manifest.

```rust
let manifest = texts::LocalizationManifest::from_file(texts::MANIFEST_PATH)?;
```

`MANIFEST_PATH` is the package-relative path from Cargo metadata. Pass the
installed path if it differs. `from_file` reads only the TOML. If you already
have its text, use `texts::LocalizationManifest::parse(text, origin)`, where
`origin` includes the filename. Both calls require `manifest` and resolve
relative paths from the TOML file's directory.

The parser reads the supplied settings. It does not apply `build.rs` overrides,
change `Locale::default()` or resolve inheritance. For partial source files,
[export complete modules](cli.md#export-complete-files) before shipping them.

## Load one module from bytes

Pass readable FTL bytes to the constructor. You can replace the file read
with a download, decryption or decompression step.

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("assets/localizations/en/presentation/hud.ftl")?;
    let hud = texts::presentation::Hud::new(texts::Locale::En, bytes)?;
    println!("{}", hud.msg_greeting("Ada"));
    Ok(())
}
```

`new` moves the acquired buffer into the Fluent resource without an extra
full-source copy. Validation and parsing still allocate; this is not allocation-free
parsing. Use `new(locale, bytes.as_slice())` when retaining a buffer; the slice is copied.
Other FTL modules remain unloaded.

## Install a language after the build

Keep the English and Spanish catalogs from Get Started. Build this program
with `cargo build`. It reads a new `es-AR` package without a runtime TOML file,
parent translations or a rebuild.

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    use texts::{Locale, Translations, presentation::Hud};

    let locale = "es-ar".parse::<Locale>()?;

    match locale {
        Locale::En | Locale::Es => println!("Built in: {locale}"),
        Locale::Custom(tag) => println!("External: {}", tag.as_ref()),
    }

    let source = std::fs::read_to_string(format!("packs/{locale}/{}", Hud::PATH))?;
    let modules = [(Hud::PATH, source.as_str())];
    let catalog = Translations::from_modules(locale, &modules)?;
    println!("{}", catalog.presentation().hud().msg_greeting("Ada"));
    Ok(())
}
```

After the build, create `packs/es-AR/presentation/hud.ftl` with these contents.

```ftl
title = Inicio
greeting = ¡Buenas, { $name }!
```

Run the built executable from the package directory. With the default Cargo
target directory, the Get Started example uses `./target/debug/localization-demo`
on Linux and macOS. It prints `External: es-AR` and `¡Buenas, Ada!`.

Include the `Custom` arm when matching every variant of `Locale`. Parsing
normalizes the tag with ICU4X before checking the compiled list. For example,
`EN` resolves to `Locale::En`, while `es-ar` keeps its full spelling
`es-AR` as a `CustomLocale`. Invalid identifiers and external tags over
35 ASCII bytes after normalization return an error. This fixed capacity
keeps `Locale` copyable.

Parsing does not read files. Your application tracks installed languages.
`Locale::iter()` still lists only the compiled languages and
`Locale::default()` still selects the configured startup language.
An embedded manifest lacks the new files and reports the missing locale and
path. Supply them through a file manifest or as bytes.

For an independent package check, replace the `let catalog` and `println!`
lines after `let modules` with the following call.

```rust
Translations::validate_modules(&modules)?;
```

Ordinary loading checks the same contracts on every replacement. Keep the
previous catalog until the replacement succeeds.

## Use an older translation

Suppose an older Spanish HUD contains only `title`. The current application
also expects `greeting`. `Hud::new` rejects that file. To keep the title
and handle the missing greeting in your application, load that file with
`Hud::new_partial`.

```rust
use fluent_typed_codegen::FormatError;
use texts::{Locale, Partial, presentation::Hud};

fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let hud: Partial<Hud> = Hud::new_partial(Locale::Es, "title = Panel\n")?;

    println!("{}", hud.dsc_title().try_format()?);

    match hud.dsc_greeting().try_format("Ada") {
        Ok(text) => println!("{text}"),
        Err(FormatError::Excluded(request)) => {
            eprintln!("{} in {} is unavailable", request.key, request.path);

            for issue in request.issues() {
                eprintln!("{}: {}", issue.key, issue.cause);
            }
        }
        Err(error) => return Err(error.into()),
    }

    Ok(())
}
```

The program prints `Panel`. The diagnostic names `greeting` in
`presentation/hud.ftl`. Use `hud.report().issues()` for all issues,
including obsolete keys with no descriptor. Each issue can identify the
original key, a byte range and messages that depend on it.

An incompatible attribute excludes its whole message. References through
terms and unselected branches also count. The loader checks the surviving
messages again against the original bytes. Invalid syntax, duplicate
definitions, missing reference targets and cycles reject the entire file.
The file also fails when the schema expects messages and none remain usable.

Even when the report is empty, `Partial<Hud>` exposes checked descriptors
only. A call to `try_format` returns `FormatError::Excluded` before
converting arguments for an unavailable message. A failure inside Fluent
returns `FormatError::Fluent`. Use `error.l10n_error()` to borrow the
underlying Fluent error when available.

## Load a complete language from pairs

The example has one FTL file per language, so one pair supplies every module.

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = std::fs::read_to_string("assets/localizations/en/presentation/hud.ftl")?;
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

A group such as `texts::Presentation` also accepts `from_modules`,
`validate_modules` and `from_manifest`. Supply exactly its own subtree
using complete paths such as `presentation/hud.ftl`, even for a nested
group. A group loaded from a manifest only reads those paths.

## Load every language

`load_all` accepts `(locale, logical_path, FTL_text)` triples and returns a
`HashMap<Locale, Translations>`. Supply the complete module set for **every
compiled locale**. Each external language included in the input also needs one
complete set and gets its own entry in the result. This rule applies to
`load_all_unchecked` as well. For the README's English/Spanish setup:

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let english = std::fs::read_to_string("assets/localizations/en/presentation/hud.ftl")?;
    let spanish = std::fs::read_to_string("assets/localizations/es/presentation/hud.ftl")?;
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

The macro embeds the files prepared by `build.rs`. It takes no runtime path
or `LocalizationManifest` value. Loading an embedded module reads no files.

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
This example uses the [same file layout](#load-external-ftl-files) as Get Started.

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

fn main() -> Result<(), texts::LoadError> {
    let mut screen = Screen {
        manifest: texts::manifest(),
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

Use `validate` to check a downloaded translation pack before saving it.
Validation parses the input and uses temporary memory.

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("assets/localizations/en/presentation/hud.ftl")?;
    texts::presentation::Hud::validate(&bytes)?;
    println!("The HUD translation matches the compiled contract.");
    Ok(())
}
```

For a complete language, `Translations::validate_modules(&pairs)` also checks
the module inventory. Ordinary `new`, `from_modules`, `load_all` and
`from_manifest` already validate; do not add a separate validation call before
them unless you need that separate result. It would parse the input again.

Checked loading compares [`@arg` comments](cli.md#argument-types-in-exported-files)
with the compiled signatures. If a pack declares `$count (Number)` and the
current method expects `String`, the module fails validation.
[Partial loading](#use-an-older-translation) can keep independent messages.

Older files without `@arg` still receive the ordinary checks. An unmarked
file can hide a type change. For example, an old numeric selector may
choose `other` for the string `"1"` even when [`try_format`](catalogs.md#handle-a-formatting-error)
succeeds. Test the visible result when you change an argument type.

If your application deliberately skips contract checks, use `new_unchecked`,
`from_modules_unchecked` or `load_all_unchecked`. These are safe Rust methods;
they still parse Fluent, and whole-language methods still require the exact
module inventory. Incompatible messages may later fail to format or cause an
accessor to panic. The generated `from_manifest` always validates FTL.
To skip those checks, use `manifest.read(...)` and the corresponding
unchecked byte constructor.

## Choose storage separately from the schema

`MODULES` describes compiled `(locale, logical_path)` entries. It contains no
translation bytes. `Hud::PATH` is the logical path of that generated leaf.
These values help your own loader find entries in a cache, archive or service.

`LocalizationManifest::config()`, `file_path()` and `embedded_modules()` expose
the source contract. Framework adapters can use
[`path_origin()`](build.md#file-paths-in-generated-adapters) to identify package paths.
`read(locale, path)` returns readable bytes and
`read_modules(locale, paths)` reads exactly the paths requested. They do not parse
FTL. Use your own transport for encrypted, compressed or remote content; there
is no decompressor callback or built-in archive/network protocol.
