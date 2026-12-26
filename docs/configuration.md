# Configure a catalog

Start with the [English and Spanish catalogs](../README.md#3-add-the-catalogs).
This guide adds Mexican Spanish, explains how the build chooses a parent
and shows how to keep selected entries in the source language.

- [Add a regional locale](#add-a-regional-locale)
- [Catalog settings](#catalog-settings)
- [Choose the parent](#choose-the-parent)
- [Control translation per entry](#control-translation-per-entry)
- [Check the catalog](#check-the-catalog)

## Add a regional locale

Append this table to `assets/localizations/localization.toml`.

```toml
[locales.es-MX]
parent = "es"
```

Run `cargo check`. The build now includes `texts::Locale::EsMx` even
without an `es-MX` folder. It takes both `title` and `greeting` from `es`.

To change just the title, create
`assets/localizations/es-MX/presentation/hud.ftl`.

```ftl
title = Tablero
```

Set `default-language = "es-MX"` above the first table in `localization.toml`.
Run the application again. The call to `msg_greeting("Ada")` prints
`¡Hola, Ada!`. Call `msg_title()` on the same HUD to get `Tablero`.
At runtime you can load `es-MX` alone. If a message has attributes, supply all of them
when you override it. See [Prepare a regional menu](loading.md#prepare-a-regional-menu)
for an example with a tooltip and a local term.

## Catalog settings

Here is a complete `localization.toml` for the [Get Started](../README.md#get-started)
files. English defines the typed API. The application can start in Mexican
Spanish, which inherits from Spanish. Spanish supplies its own translations
for ordinary messages.

```toml
translations-directory = "."
source-language = "en"
default-language = "es-MX"

[locales.es]
inheritance = "root"

[locales.es-MX]
parent = "es"
```

Put the top-level settings before the first table. All values below are
non-empty strings. Each optional `[locales.<tag>]` table configures one locale
at build time. Use canonical locale tags such as `en` and `es-MX`.

| Setting | Location | Required or default | Meaning |
| --- | --- | --- | --- |
| `translations-directory` | Top level | Required | Path to the locale folders relative to `localization.toml`. Use `"."` for folders beside the file. |
| `source-language` | Top level | Required | Locale whose files define message keys, references and argument annotations. Its directory must exist. |
| `default-language` | Top level | Value of `source-language` | Startup locale returned by `Locale::default()`. It must have a directory or a locale table. |
| `inheritance` | `[locales.<tag>]` | `"automatic"` | [Parent selection mode](#choose-the-parent). Also accepts `"root"` and `"explicit"`. |
| `parent` | `[locales.<tag>]` | Unset | Direct parent for missing translations. When omitted, `inheritance` determines whether to search for a parent. |

In `Cargo.toml`, set `catalog` under `[package.metadata.localization]` to the
path of this file relative to the consuming package. That path can use `..`
to reach shared sources. Inside `localization.toml`, `translations-directory`
must be relative and cannot contain `..` components, backslashes, `:` or `#`.

For `en/` and `es/` beside the TOML, set `translations-directory = "."`.
For `ftl/en/` and `ftl/es/`, set `translations-directory = "ftl"`.
The legacy alias `languages-directory` still works. Specify exactly one of
the two keys. The generator treats each visible subdirectory as a locale,
skips hidden directories such as `.history` and rejects symbolic links.

With the settings above, `texts::Locale::default()` returns `texts::Locale::EsMx`
and `texts::DEFAULT_LANGUAGE` is `"es-MX"`. Omitting `default-language` selects
`texts::Locale::En` and sets `texts::DEFAULT_LANGUAGE` to `"en"`. An empty
value is an error. In both cases, `texts::SOURCE_LANGUAGE` is `"en"`.

[Get Started](../README.md#4-use-the-generated-api) passes `Locale::default()`
to `Translations::from_manifest`. This default is fixed at build time.
Pass a specific locale such as `texts::Locale::Es` to load another language.

The source locale supplies the complete module tree. Missing ordinary
messages without a usable parent are errors.

## Choose the parent

Each `[locales.<tag>]` table can specify a direct `parent` and an
`inheritance` mode.

| Mode | Where missing ordinary translations come from | Automatic parent for others |
| --- | --- | --- |
| `automatic` (default) | Explicit parent if set, otherwise the first eligible catalog in the [ICU4X fallback chain](https://docs.rs/icu_locale_fallback/2.4.0/icu_locale_fallback/struct.LocaleFallbacker.html) | Yes |
| `root` | No parent. Specifying one is an error. | Yes |
| `explicit` | Only an explicit parent, if any | No. A child can name it explicitly. |

To require complete independent translations, use
`inheritance = "root"` on that locale. The exception for excluded entries
still applies. Neither `default-language` nor the active application language
chooses the parent.

Automatic selection uses ICU4X defaults and the available catalogs. For
example, `es-MX` may inherit from `es-419` before `es`, and `hi-Latn` can
reach `en-IN`. Results can change with ICU data. Missing directories in a
partial snapshot can change them too. Pin `parent` to keep a specific link.
A missing explicit parent, a self-reference or a cycle fails validation.

For a project with complete `es` and `es-419` catalogs, replace the earlier
`[locales.es-MX]` table with these two tables. Mexican Spanish will use
`es-419`. Other locales skip `es-419` during automatic selection.

```toml
[locales.es-419]
inheritance = "explicit"

[locales.es-MX]
parent = "es-419"
```

## Control translation per entry

Place one directive per line in a single-`#` comment directly above the
source-language message or term. The following independent examples show the three
directives. The generator reads these rules only in the source language.
Use either `@translate` or a locale filter on a given entry. A filter type
requires a list. See [Interpret warnings](errors.md#interpret-warnings)
for duplicate rules and intentional overrides.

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

## Check the catalog

Unknown top-level fields in Cargo localization metadata and the catalog TOML
are ignored. Locale tables accept only the fields above. Invalid settings,
unsafe paths, extra modules, duplicate keys and incompatible contracts fail
generation. The generator leaves translator files untouched.
Use `fluent_typed_codegen::from_cargo()` for custom `Result`-based build-error handling.
It reports `BuildError` on failure. Configuration parsers report `ConfigError`. See
[typed errors](errors.md) for matching variants and preserving error causes.

Use the experimental `cargo fluent-codegen` tool to
[inspect the result](loading.md#inspect-the-result), [repair a regional menu](errors.md#repair-a-regional-menu)
and [export complete files](loading.md#export-and-load-the-menu).
