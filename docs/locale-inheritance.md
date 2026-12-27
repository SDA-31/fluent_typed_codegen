# Locale inheritance

**Locale inheritance is automatic by default.** At build time, the generator
uses [ICU4X locale fallback](https://docs.rs/icu_locale_fallback/2.4.0/icu_locale_fallback/struct.LocaleFallbacker.html)
to choose a parent. It fills in missing messages from the parent chain
so the application can load each locale on its own.

[Automatic inheritance](#automatic-inheritance) ·
[Override one message](#override-one-message) ·
[Choose a parent](#choose-a-parent) ·
[Trace a missing translation](#trace-a-missing-translation) ·
[Terms and attributes](#terms-and-attributes)

## Automatic inheritance

The generator discovers locales from directories and `[locales.<tag>]` tables.
In `automatic` mode, if you omit `parent`, ICU4X supplies an ordered list of
candidates. The generator skips the locale itself, locales missing from the
project and locales marked `explicit`. The first remaining candidate becomes
the parent. If none qualifies, the locale has no parent.

`source-language` defines the typed API. `default-language` selects the
startup language. Neither setting makes a locale the parent of all others.

- **Locale names** follow [BCP 47 (RFC 5646 §2)](https://www.rfc-editor.org/rfc/rfc5646.html#section-2).
  Use the [canonical spelling supported by the generator](configuration.md#catalog-settings).
- **Parent order** comes from ICU4X with its default settings and bundled
  [Unicode CLDR parent locale data](https://www.unicode.org/reports/tr35/tr35.html#Parent_Locales).
  A parent can have a different region, even when a shorter tag exists.
- **Locale filters** use [RFC 4647 §3.3.2](https://www.rfc-editor.org/rfc/rfc4647.html#section-3.3.2)
  to [match the target tag](translation-rules.md#match-a-locale-range).
  The range `es-419` does not match `es-MX` even when `es-MX` inherits from `es-419`.

## Override one message

Start with the English and Spanish HUD from [Get Started](../README.md#3-add-the-catalogs).
Keep `localization.toml` unchanged. Create
`assets/localizations/es-MX/presentation/hud.ftl` with just one line.

```ftl
title = Tablero
```

The new directory adds `Locale::EsMx` to the generated API. ICU4X considers
`es-419` (Latin American Spanish) before `es`. This project has no `es-419`,
so the generator picks `es` and inherits the greeting.

| Call on the HUD | Spanish (`es`) | Mexican Spanish (`es-MX`) | Why |
| --- | --- | --- | --- |
| `msg_title()` | Panel | Tablero | The regional file defines `title`. |
| `msg_greeting("Ada")` | ¡Hola, Ada! | ¡Hola, Ada! | The regional file omits `greeting`. |

To start in Mexican Spanish, set `default-language = "es-MX"` at the top
level of [`localization.toml`](configuration.md#catalog-settings). You can
also request `texts::Locale::EsMx` directly in Rust.

## Choose a parent

To keep using `es` even if the project later adds `es-419`, pin the parent
in `localization.toml`.

```toml
[locales.es-MX]
parent = "es"
```

This table also declares `es-MX` if it has no directory. In that case the
entire HUD comes from `es`. Each locale can have at most one direct parent.

| `inheritance` | Where this locale looks for missing translations | Can other locales pick it automatically? |
| --- | --- | --- |
| `"automatic"` (default) | The named `parent`, otherwise the first eligible locale in ICU4X's fallback chain | Yes |
| `"root"` | Nowhere. A `parent` setting is an error. | Yes |
| `"explicit"` | Only the named `parent`, if present | No. A child can still name it. |

Use `root` when a locale must stand on its own but may supply other locales.
Use `explicit` when only children that name this locale may inherit from it.

### What changes in a chain of three locales?

Add `es-419` to the project and remove `parent = "es"` from
`[locales.es-MX]` to restore automatic selection. The search now depends
on the mode you choose for `es-419`.

| Mode on `es-419`, without a named parent | Search order for a missing `es-MX` message |
| --- | --- |
| `automatic` | Look in `es-419`, then `es`. |
| `root` | Look in `es-419` and stop. Missing ordinary entries are errors. |
| `explicit` | Skip `es-419` and look in `es`. |

To let only selected children use `es-419`, name it in each child.
Replace the two locale tables with the following settings. Now `es-419`
can also reuse translations from `es`.

```toml
[locales.es-419]
inheritance = "explicit"
parent = "es"

[locales.es-MX]
parent = "es-419"
```

### Why did a parent change?

Adding or removing a locale can change which candidate the generator finds
first. Updating ICU4X can also change the fallback data. Some chains even
cross language boundaries, such as `hi-Latn` to `en-IN`. Give translators
the same set of locales as the build.

On a repeat build the generator warns when a direct parent changes, even if
the text stays the same. It compares with the last successful build of this
catalog in the same output directory. A clean build has no baseline. Cargo
can replay cached warnings. Checks and exports leave the baseline alone.
[Inspect the chain](cli.md#find-the-source-of-a-message) and set `parent`
if you need a stable choice. An unknown parent, self-reference or cycle
fails validation.

## Trace a missing translation

For each message in the source module, the generator checks the same
module path in the target locale.

1. A local definition wins. If it is invalid, fix it or remove it entirely.
2. If the [translation rule](translation-rules.md#choose-languages) resolves
   to `no` for this target, use the source definition directly. This also
   works for a root locale.
3. Otherwise, follow the parent chain to the nearest file that defines
   this message. If none does, the build reports a missing translation.

Only definitions written in a file can pass to children. A copied line
counts, even when its wording matches the parent. A source template inserted
by a filter for one parent does not pass to its children. The source language
supplies ordinary translations only if it occurs in the chain.

## Terms and attributes

A local message replaces its value **and all its attributes**. If `play`
has a `.tooltip`, translate both together or omit `play` to inherit both.
A local value with a missing tooltip fails validation.

Fluent resolves terms in the assembled target module. The
[Spanish menu](../examples/regional-menu/assets/localizations/es/menu.ftl)
defines the harvest message below. The
[Mexican Spanish menu](../examples/regional-menu/assets/localizations/es-MX/menu.ftl)
inherits the sentence and overrides `-crop`.

```ftl
harvest = Has cosechado { -crop }.
```

| Locale | Term | Result |
| --- | --- | --- |
| `es` | `-crop = patatas` | Has cosechado patatas. |
| `es-MX` | `-crop = papas` | Has cosechado papas. |

Check agreement when a term changes gender or number. For example, changing
`patatas` to `tomates` in `Las { -crop } están listas.` also requires changing
the message to `Los { -crop } están listos.` Structural checks cannot catch
that grammar error.

The generator keeps local terms and follows term references from retained
definitions, including attributes and nested terms. It checks those terms
for broken references and cycles. A message and a term in the same module
must have distinct identifiers.

[Run the regional menu](../examples/regional-menu/README.md) to see a local
tooltip, an inherited message and an untranslated product name together.
For external storage, [export complete files](cli.md#export-complete-files).
Runtime loaders never fetch a parent to fill a gap.
