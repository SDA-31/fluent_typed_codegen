# Locale inheritance

Mexican Spanish can use the Spanish greeting and give the dashboard a
different title. Only the title needs a translation in `es-MX`. The build
combines the two files so the application can load `es-MX` on its own.

[Override one message](#override-one-message) ·
[Choose a parent](#choose-a-parent) ·
[Trace a missing translation](#trace-a-missing-translation) ·
[Terms and attributes](#terms-and-attributes)

## Override one message

Start with the English and Spanish HUD from [Get Started](../README.md#3-add-the-catalogs).
Append this table to [`localization.toml`](configuration.md#catalog-settings).

```toml
[locales.es-MX]
parent = "es"
```

That is enough to add `Locale::EsMx` to the generated API. Without an
`es-MX/` directory, the entire HUD comes from `es/`. To change just the
title, create `assets/localizations/es-MX/presentation/hud.ftl`.

```ftl
title = Tablero
```

| Call on the HUD | Spanish (`es`) | Mexican Spanish (`es-MX`) | Why |
| --- | --- | --- | --- |
| `msg_title()` | Panel | Tablero | The regional file defines `title`. |
| `msg_greeting("Ada")` | ¡Hola, Ada! | ¡Hola, Ada! | The regional file omits `greeting`. |

To start the example in Mexican Spanish, set `default-language = "es-MX"`
**above** the first TOML table. The application can also request
`texts::Locale::EsMx` directly. Changing the startup language leaves the
parent chain intact.

## Choose a parent

The generator discovers locales from directories and `[locales.<tag>]`
tables. Each locale has at most one direct parent. Set `parent` to name it,
or leave the choice to `inheritance`.

| `inheritance` | Where this locale looks for missing translations | Can other locales pick it automatically? |
| --- | --- | --- |
| `"automatic"` (default) | The named `parent`, otherwise the first eligible locale in ICU4X's fallback chain | Yes |
| `"root"` | Nowhere. A `parent` setting is an error. | Yes |
| `"explicit"` | Only the named `parent`, if present | No. A child can still name it. |

**Which mode should I use?** To pin Mexican Spanish to Spanish, just set
`parent = "es"`. Use `root` when a translation must stand on its own but
may supply other locales. Use `explicit` when other locales should only
inherit from it by request.

### What changes in a chain of three locales?

Suppose the project has `es`, `es-419` and `es-MX`, and the ICU4X chain
for `es-MX` visits `es-419` before `es`. Remove any named `parent` from the
earlier `[locales.es-MX]` table so the generator picks its parent
automatically. Then change only `[locales.es-419]`.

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

Automatic selection follows [ICU4X locale fallback](https://docs.rs/icu_locale_fallback/2.4.0/icu_locale_fallback/struct.LocaleFallbacker.html)
with its default settings. The first eligible project locale wins. ICU data
can even connect different languages, for example `hi-Latn` and `en-IN`.
Changing that data or adding or removing a locale can change the selection.
Give translators the same set of locales as the build.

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
2. If a [translation rule](translation-rules.md) excludes the target, use
   the source definition directly. This also works for a root locale.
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
