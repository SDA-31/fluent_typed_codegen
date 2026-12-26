# Migrate from fluent_typed_codegen 0.3.0 to 0.4.0

Keep your `build.rs` call, `translations!` declaration, generated accessors
and checked constructors. Review the startup language, catalog layout,
missing translations and the files you deliver to the application.

## Update both dependencies

Use the 0.4.0 source checkout for both dependencies. Adjust the patch path
to its location. In a workspace, place the patch in the workspace root.
Keep `manifest` alongside `runtime` if the application reads TOML at runtime.

```toml
[dependencies]
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["runtime"] }

[build-dependencies]
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["build"] }

[patch.crates-io]
fluent_typed_codegen = { path = "../fluent_typed_codegen" }
```

Use Cargo resolver 2 or 3 as before. Update the application lockfile and
check that both dependencies resolve to the same checkout. The host uses
ICU4X fallback data. Normal `runtime` consumers need no new features.

## Check the startup language

**Breaking change.** Generated `Locale::default()` now returns the startup
language configured at build time. With `source-language = "en"` and
`default-language = "es"`, the same call now returns `Locale::Es` where
0.3.0 returned `Locale::En`. This also affects fields initialized through
`#[derive(Default)]`.

If your application should start in the configured language, use
`texts::Locale::default()` directly. If it needs the language that defines
the typed API, use `texts::Locale::En` for this example or parse
`texts::SOURCE_LANGUAGE` as `texts::Locale` for any catalog.

## Review your catalogs

**Breaking change.** The generator, CLI and runtime manifest parser now require
an explicit translation directory. If you previously omitted the key, add
this line at the top of `localization.toml`, before any table headers.

```toml
translations-directory = "."
```

This keeps locale folders beside the TOML file. Keep existing paths such as
`translations-directory = "translations"` if your project uses a subdirectory.
The legacy `languages-directory` alias still works. Specify only one key.

Existing `default-language` values still work. If the startup and source
languages match, you can omit `default-language` once every tool and runtime
that reads this TOML uses 0.4.0 or later. Older parsers require the key.
See [catalog settings](../configuration.md#catalog-settings).

1. Keep the source language complete. Full translations can stay in place.
   Other locales now use automatic inheritance by default. A missing
   regional message or file can resolve successfully through a parent.
   To keep the previous requirement for independent translations, declare
   each such locale as a root. Source exclusions still apply.

   ```toml
   [locales.es-MX]
   inheritance = "root"
   ```

2. Inspect existing `[locales.<tag>]` tables. These now add locales to the
   generated enum even without directories. Only `parent` and `inheritance`
   are allowed there. Review exhaustive matches over `Locale`.
3. Review source comments for `@translate`, `@localeFilterType` and
   `@localeFilterList`. They now control when missing entries use the
   original. See [entry rules](../configuration.md#control-translation-per-entry).
   Keep type annotations. A local override must include all its attributes.
4. Check local references, including those in unused terms. Repair missing
   targets, cycles, generated name conflicts and changes to structured
   markers. Exercise the actual accessors for
   [known upstream limitations](../errors.md#known-upstream-limitations).

## Regenerate and deliver complete files

Build the [experimental CLI](../loading.md#inspect-the-result) from the
same checkout. From the application directory, inspect the parent graph
and message origins before exporting to a fresh directory.

```sh
cargo fluent-codegen check
cargo fluent-codegen origins
cargo check --locked
cargo fluent-codegen export --destination delivery/ftl
```

Run the application's translation tests. If a newly available parent
changes existing wording, set `parent` explicitly or retain a local override.

`embed_manifest!` includes prepared bytes. For external storage, package
the export with the correct runtime paths. An incomplete source file
cannot replace a complete standalone module. Runtime constructors do not
interpret directives or consult parents. Keep edited sources separate
from the exported tree.

Check candidate updates using [a verifier built with the deployed
application](../loading.md#check-updates-with-an-existing-build). Test both
a prose edit and an incompatible argument change. If the compiled schema
or locale inventory changes, rebuild and distribute the matching consumer.

[All migration paths](README.md) · [Changelog](../../CHANGELOG.md)
