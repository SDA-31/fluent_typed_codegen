# Generated catalog API

The examples use the English and Spanish files from [Get Started](../README.md#get-started).
For complete programs, see [Loading translations in a Rust application](runtime-loading.md).

- [Typed translation scopes](#typed-translation-scopes)
- [Inspect a message](#inspect-a-message)
- [Handle a formatting error](#handle-a-formatting-error)
- [Loading and replacing translations](#loading-and-replacing-translations)
- [Explicit file and embedded sources](#explicit-file-and-embedded-sources)
- [Naming and references](#naming-and-references)
- [External storage and translation packs](#external-storage-and-translation-packs)

## Typed translation scopes

```rust
fluent_typed_codegen::translations!(pub mod texts);

fn draw(translations: &texts::Translations) {
    let presentation: &texts::Presentation = translations.presentation();
    let hud: &texts::presentation::Hud = presentation.hud();
    println!("{}", hud.msg_title());
}
```

Folders become snake_case modules and named group types. Each FTL file becomes
a PascalCase leaf type. The example generates the following types.

| Catalog path | Generated type | Accessor |
| --- | --- | --- |
| Whole language | `texts::Translations` | `Translations::from_modules(locale, &modules)?` |
| `presentation/` | `texts::Presentation` | `translations.presentation()` |
| `presentation/hud.ftl` | `texts::presentation::Hud` | `translations.presentation().hud()` |

Leaf types expose message methods through `Deref`. Use `texts::presentation::Hud`
directly. Extra parameter and result types appear beside the leaf with its
name as a prefix. In the [inline element example](../examples/elements/README.md),
the [HUD](../examples/elements/assets/localizations/en/presentation/hud.ftl)
defines `prompt`. Its result type is `texts::presentation::HudPrompt`. The same key in another file can have a
different type.
Clones share immutable catalogs through `Arc`.

## Inspect a message

Call `hud.msg_greeting("Ada")` when you need the text. To inspect the key or
the argument list as well, use a descriptor from the same HUD.

```rust
let hud = translations.presentation().hud();
let greeting = hud.dsc_greeting();
assert_eq!(greeting.info.key, "greeting");
assert_eq!(greeting.info.arguments[0].name, "name");
assert_eq!(greeting.format("Ada"), hud.msg_greeting("Ada"));
```

The descriptor borrows the module. `owner()` returns that module, and
`info` points to the static metadata also used for [validation errors](errors.md#inspect-a-module-error).
`format` takes the same arguments and returns the same type as the message
method, including a structured result for [inline elements](../examples/elements/README.md).

If you add an attribute in each locale, the descriptor groups it under the
message. For example, in the English HUD, replace the existing `title` with
the following entry.

```ftl
title = Dashboard
    .tooltip = Open the dashboard
```

```rust
let title = hud.dsc_title();
assert_eq!(title.tooltip.format(), hud.msg_title_tooltip());
assert!(std::ptr::eq(title.tooltip.owner(), hud));
```

For a message with only attributes, `info.has_value()` returns `false`.
Only its attributes have `format` and `try_format` methods. The attribute names
`.info`, `.owner`, `.format` and `.try-format` become `_info`, `_owner`, `_format`
and `_try_format` to keep descriptor methods and metadata accessible.
You can set the `msg_` and `dsc_` prefixes independently in [build.rs](build.md#build-two-editions).

## Handle a formatting error

A translation editor can preview a draft while the translator is still
working on the tooltip. Use `try_format` to handle an error for that one
field. It takes the same arguments as `format` and returns
`Result<T, fluent_typed_codegen::fluent_typed::L10nError>`. For a structured
message, `T` is the same generated struct you get from the direct method.

With the `title` and `.tooltip` above, the editor can show the draft title
and keep the last good tooltip.

```rust
let draft = texts::presentation::Hud::new_unchecked(texts::Locale::En, "title = Overview")?;
let title = draft.dsc_title();
let heading = title.try_format()?;
let tooltip = title.tooltip.try_format().unwrap_or_else(|error| {
    eprintln!("{error}");
    hud.msg_title_tooltip()
});
```

Here `hud` is the previously loaded, working translation. The application
chooses what to show on error. Use checked loading for translation packs.
The editor deliberately skips contract checks for its own draft.
`try_format` cannot detect a wrong translation that Fluent successfully formats.

On a partial module, the same descriptor call returns
`Result<T, fluent_typed_codegen::FormatError>`. An excluded message fails
before Fluent receives the arguments. Inspect its [original cause and dependents](errors.md#inspect-an-excluded-message).
Checked loaders also compare [argument annotations](cli.md#argument-types-in-exported-files)
against the compiled method. An older file without annotations still goes
through the usual contract checks.

## Loading and replacing translations

Use `texts::Locale::default()` for the [startup language](configuration.md#catalog-settings)
chosen at build time. Its language tag is `texts::DEFAULT_LANGUAGE`. To use a
different startup language from a runtime manifest, parse
`manifest.config().default_language` as `texts::Locale` and pass it to the loader.
A supported tag outside the compiled list parses as `Locale::Custom`.
The application supplies its [files and language selector](runtime-loading.md#install-a-language-after-the-build).
Parsing a tag alone does not check whether the user installed a translation.

To load just the HUD, pass its locale and the bytes of `presentation/hud.ftl`.

```rust
let hud = texts::presentation::Hud::new(locale, bytes)?;
println!("{}", hud.msg_greeting("Ada"));
```

Choose one operation for each input buffer.

| Goal | Call |
| --- | --- |
| Load and validate | `Hud::new(locale, bytes)?` |
| [Keep compatible messages](runtime-loading.md#use-an-older-translation) | `Hud::new_partial(locale, bytes)?` |
| Validate without keeping a catalog | `Hud::validate(&bytes)?` |
| Skip contract checks on trusted input | `Hud::new_unchecked(locale, bytes)?` |

`Hud::PATH` identifies the file and `hud.locale()` returns the selected locale.

Both constructors accept `Into<Vec<u8>>`, matching fluent-typed. Pass a fresh
`Vec<u8>` or `String` by value to transfer its allocation into the Fluent resource.
Pass `bytes.as_slice()` when retaining a buffer. The constructor copies that
slice once. `&Vec<u8>` needs this explicit slice conversion. `from_manifest`
automatically consumes file buffers and copies embedded bytes once. Parsing and
validation still allocate their own structures. Generated scopes also implement
`Debug`, so loading results support `unwrap_err()`.

Checked loading validates message keys and attributes, local references
and upstream typed contracts. Terms may vary between translations. See
[known upstream limitations](errors.md#known-issues)
for conflicting argument types in message references and structured `(Element)` messages.
`new_unchecked` is a **safe** method that skips those compatibility checks. UTF-8
and Fluent parsing still run. Incompatible input may later cause accessor panics
or formatting failures. No constructor retains a borrow of the supplied bytes.
Standalone validation uses temporary allocations. Validating then constructing
parses again. Normal checked loading requires no separate validation call.

For complete languages, use `Translations::from_modules(locale, modules)` or
`from_modules_unchecked`. Pairs contain `(logical_path, FTL_text)`. Both reject
missing, duplicate and unknown module paths. `validate_modules(modules)` checks
without retaining a catalog. `load_all` / `load_all_unchecked` accept
`&[(Locale, &str, &str)]` and return `HashMap<Locale, Translations>`. Every compiled
locale must have a complete module set.

Errors use the generated `LoadError` enum. Module diagnostics retain logical path
and, for construction, locale. Applications own fallback, caching, publication,
and module lifetime. Formatting a message never starts I/O.

## Explicit file and embedded sources

`LocalizationManifest` is one immutable source contract shared across generated
catalogs. It contains configuration and an origin or static byte references,
and holds no parsed catalogs. Enable `manifest` on the normal dependency
for TOML parsing. Choose a leaf or the entire language after opening the file.

```rust
let manifest = fluent_typed_codegen::LocalizationManifest::from_file(runtime_path)?;
let hud = texts::presentation::Hud::from_manifest(locale, &manifest)?;
```

The [file-loading recipe](runtime-loading.md#read-files-through-a-manifest) includes
the exact dependency change and a complete `main`.

`from_file` reads only TOML. The leaf constructor reads only its own module for
one language. To read a complete language in one call, use
`texts::Translations::from_manifest(locale, &manifest)?` instead.
`parse(source, origin)` accepts already obtained TOML without I/O. `config`, `file_path` and
`embedded_modules` allow engines to inspect the contract and use their own loader.
`read(locale, path)` and `read_modules(locale, paths)` expose readable bytes for
inspection without parsing. Runtime paths need not match build-time paths.

For embedding, `build.rs` prepares the data. Declare a named manifest at
module scope to [embed one module](runtime-loading.md#embed-one-module).

```rust
texts::embed_manifest! {
    pub const HUD = presentation::Hud;
}
```

Then load the HUD with `texts::presentation::Hud::from_manifest(locale, &HUD)?`.

`embed_manifest!` accepts only an empty invocation or a block declaring constants
of type `LocalizationManifest`. Selectors inside the block are paths relative to
this generated tree, without `texts::`. Ordinary `use` imports and aliases remain
available for catalog construction and resources. Selectors always use the original schema path.

Each selector embeds the chosen files in **every compiled language**.
`const PRESENTATION = Presentation;` includes the group and its descendants.
`const ALL = Translations;` or `texts::embed_manifest!()` includes the entire
tree. Combining selectors includes the union of their files.

Without a macro invocation, the generated tree embeds no FTL, even in debug
builds without LTO or linker stripping. A macro inside `if false` still
expands. At runtime the constructor parses the selected locale. Dropping a
catalog releases parsed data once its last clone is gone. The embedded
bytes stay in the executable.

The generated macro is crate-local, including inside a `pub mod texts`.
A library can expose its own manifest constant alongside catalog aliases.

Upgrading an existing application? Use the [Migration Guide](migrations/README.md)
to choose the upgrade path from your current version.

## Naming and references

Names normalize to snake_case modules/accessors and PascalCase types. Keywords
use raw identifiers. Ambiguous names and file/directory collisions are rejected.
Local messages, terms and attributes may reference one another in the same file.
Missing references and cycles fail. Cross-file references/shared-term imports
are not supported. Existing key prefixes are not rewritten.

## External storage and translation packs

Read or download the files and decode any archives in your application.
`Translations::from_modules` accepts the resulting UTF-8 FTL strings. This
example takes a complete language from a `BTreeMap<String, String>` named
`files`. It keeps the current translation until the replacement validates.

```rust
let modules: Vec<_> = files.iter()
    .map(|(path, source)| (path.as_str(), source.as_str()))
    .collect();
let next = texts::Translations::from_modules(locale, &modules)?;
current = next; // Replace only after the complete candidate validates.
```

Use paths **below the locale directory** such as `presentation/hud.ftl`.
Omit the locale prefix, absolute path and storage URL. Input order does
not matter. You can release the input buffers once the catalog owns its data.
Supply one consistent revision. Schema checks cannot detect a mixture of
individually compatible revisions. The application owns publication and UI updates.

Run the [export step](cli.md#export-complete-files) and package
the resulting complete FTL files. The generator reads source files at build
time. Runtime loading assumes inheritance and filtering have already run.
If you call `LocalizationManifest::from_file`, also ship the TOML and preserve
its relative directory layout. With an existing `CatalogConfig`, use
`from_config` to load the same FTL files without shipping the TOML.

`MODULES` records `(locale, relative module path)` without translation data.
`MANIFEST_PATH` and `TRANSLATIONS_DIRECTORY` describe the build-time layout.
Runtime storage addresses and loader roots belong to the application.
Use [a verifier compiled with the deployed build](../examples/regional-menu/README.md#test-an-update-with-the-same-executable)
to check a new translation pack against its consumer.

Compatible prose updates need no new executable. Compiled locales, module paths
and typed contracts still require regeneration when changed. There is no implicit
embedded fallback. Applications explicitly choose any fallback source.
