# Migrate from fluent_typed_codegen 0.3.0 to 0.4.0

Keep `translations!` and the standard `build()` call. In
`[package.metadata.localization]`, rename `catalog` to `manifest`.
Custom build scripts that call `from_cargo()` should use `try_build()`.
See the [full list of renames](README.md#update-a-generated-catalog).

When matching `LoadError::Module`, [replace `message` with `source`](README.md#update-error-handling).
Add `Locale::Custom(tag)` to exhaustive matches and
[check which packs are installed](README.md#handle-external-languages-and-older-files).

## Update both dependencies

Update both entries in your application's `Cargo.toml`.
Keep `manifest` alongside `runtime` if the application reads TOML at runtime.

```toml
[dependencies]
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["runtime"] }

[build-dependencies]
fluent_typed_codegen = { version = "0.4.0", default-features = false, features = ["build"] }
```

Use Cargo resolver 2 or 3 as before. Update the application lockfile and
check that both dependencies resolve to the same version. The host uses
ICU4X fallback data. Normal `runtime` consumers need no new features.

## Update fluent-typed

The generator now re-exports `fluent-typed` 0.11.0. If you also depend on it
directly, update that dependency to match. Remove calls to
`BuildOptions::with_allow_duplicate_keys` and keep each definition unique.

Callers now inherit typed arguments from referenced messages. Check for
[conflicting argument types](../errors.md#a-message-has-no-generated-method)
when a method is missing. Recheck external translations before shipping.
Checked loading can now reject invalid uses of boolean arguments and
missing arguments in nested term references.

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

If you used `languages-directory`, rename it to `translations-directory` and
keep the same path. If both keys are present, remove `languages-directory`.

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
3. Review [`@translate`](../translation-rules.md#keep-the-original),
   [`@localeFilterType`](../translation-rules.md#localefiltertype) and
   [`@localeFilterList`](../translation-rules.md#localefilterlist) in source
   comments. A filter selects where `@translate` applies. Other locales use
   the opposite rule. A list alone means `@translate=yes` with `include`.
   Keep type annotations. A local override must include all its attributes.
4. Check local references, including those in unused terms. Repair missing
   targets, cycles, generated name conflicts and changes to structured
   markers. Exercise the actual accessors for
   [known upstream limitations](../errors.md#known-issues).

## Regenerate and deliver complete files

Build the [experimental CLI](../cli.md#build-the-command) from the
matching generator version. From the application directory, inspect the parent graph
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

Use the [deployed executable](../../examples/regional-menu/README.md#test-an-update-with-the-same-executable)
to test a wording change and an incompatible argument change. Rebuild to change
the compiled schema, embedded files or named locale variants. A compatible
[external language](../runtime-loading.md#install-a-language-after-the-build)
can ship separately.

[All migration paths](README.md) · [Changelog](../../CHANGELOG.md)
