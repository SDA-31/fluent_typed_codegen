# Configure `localization.toml`

Use this file to locate your translations, choose the source and startup
languages, and declare regional locales. For a new project, start with
[the two required settings](../README.md#3-add-the-catalogs).

- See [Catalog settings](#catalog-settings) for every key and its default.
- [Locale inheritance](locale-inheritance.md) explains which parent supplies
  missing messages and how to override a single translation.
- In FTL comments, use [`@translate=no`](translation-rules.md#keep-the-original)
  to keep the original. Select where the rule applies with
  [`@localeFilterType`](translation-rules.md#localefiltertype) and
  [`@localeFilterList`](translation-rules.md#localefilterlist).
- [Cargo CLI reference](cli.md) covers checking and exporting a catalog.

## Catalog settings

This complete `localization.toml` uses the [Get Started](../README.md#get-started) files.
English defines the typed API. The application starts in Mexican Spanish
and reuses the Spanish translations. Spanish has no parent.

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
The generator supports at most one variant subtag per locale.

| Setting | Location | Required or default | Meaning |
| --- | --- | --- | --- |
| `translations-directory` | Top level | Required | Path to the locale folders relative to `localization.toml`. Use `"."` for folders beside the file. |
| `source-language` | Top level | Required | Locale whose files define message keys, references and argument annotations. Its directory must exist. |
| `default-language` | Top level | Value of `source-language` | Startup locale returned by `Locale::default()`. It must have a directory or a locale table. |
| `inheritance` | `[locales.<tag>]` | `"automatic"` | [Parent selection mode](locale-inheritance.md#choose-a-parent). Also accepts `"root"` and `"explicit"`. |
| `parent` | `[locales.<tag>]` | Unset | Direct parent for missing translations. When omitted, `inheritance` determines whether to search for a parent. |

In `Cargo.toml`, the `manifest` field under `[package.metadata.localization]`
points to `localization.toml` relative to the package directory. This path
can use `..` to reach shared sources. Inside `localization.toml`,
`translations-directory` must be relative and cannot contain `..` components,
backslashes, `:` or `#`.

For `en/` and `es/` beside the TOML, set `translations-directory = "."`.
For `ftl/en/` and `ftl/es/`, set `translations-directory = "ftl"`.

The generator treats each visible subdirectory as a locale,
skips hidden directories such as `.history` and rejects symbolic links.

With the settings above, `texts::Locale::default()` returns `texts::Locale::EsMx`
and `texts::DEFAULT_LANGUAGE` is `"es-MX"`. Omitting `default-language` selects
`texts::Locale::En` and sets `texts::DEFAULT_LANGUAGE` to `"en"`. An empty
value is an error.

In both cases, `texts::Locale::SOURCE` is `texts::Locale::En`. Its tag is
`texts::SOURCE_LANGUAGE` (`"en"`). Use the typed constant to load the language
that defines the generated API, even when the startup language differs.

[Get Started](../README.md#4-use-the-generated-api) passes `Locale::default()`
to `Translations::from_manifest`. This default is fixed at build time.
Pass a specific locale such as `texts::Locale::Es` to load another language.

The source locale supplies the complete module tree. Each other locale
can supply its own messages, inherit them, or use the source template
for [excluded entries](translation-rules.md#keep-the-original).

To change the startup language or translation directory for one edition,
use [build options](build.md#build-two-editions). They apply to that build
only. The CLI reads the original manifest.

## Check the catalog

Run `cargo check` to validate the catalog and generate the Rust API.
The generator rejects the old `catalog` key in localization metadata, even alongside
`manifest`. The generator ignores other unknown top-level fields in the
metadata and manifest. Locale tables accept only the fields above. Invalid settings,
unsafe paths, extra modules, duplicate keys and incompatible contracts fail
generation. The generator leaves translator files untouched.

Use [`cargo fluent-codegen origins`](cli.md#find-the-source-of-a-message)
to trace a translation to its file. For custom build scripts, see
[typed errors](errors.md#typed-errors) and [catalog checks in Rust](errors.md#check-a-catalog-from-rust).
