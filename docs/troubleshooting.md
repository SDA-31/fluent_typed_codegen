# Troubleshooting

Start with the first error from Cargo. If a later message says the generated
module is missing, the earlier error usually explains why. For programmatic
handling, see [Typed errors](errors.md#typed-errors).

| Symptom | What to check |
| --- | --- |
| `Hud::new`, `from_manifest`, `texts::manifest()` or `embed_manifest!` is missing | Use version 0.4.0 from [Get Started](../README.md#get-started) in **both** Cargo sections. |
| `embed_manifest!` rejects a constant declaration | Use 0.4.0 in both normal and build dependencies. Selectors are relative schema paths, not application aliases. |
| `translations!` cannot find `OUT_DIR` or `translations.rs` | Add the [build.rs](../README.md#2-run-generation-from-buildrs) beside the application's Cargo.toml and enable `build` on its build dependency. Resolve any earlier generation error first. |
| `LocalizationManifest::from_file` or `parse` is missing | Enable `manifest` on the **normal** dependency, as in the [runtime TOML example](runtime-loading.md#read-localizationtoml-at-runtime). A build dependency's features do not enable runtime APIs. |
| `translations!` asks for `runtime`, or manual output cannot resolve Fluent imports | Enable `runtime` on the **normal** dependency, as in [Get Started](../README.md#get-started). For manual inclusion, also [import the support crate and both Fluent libraries](build.md#features-and-dependency-boundaries). |
| Missing required field `translations-directory` | Set `translations-directory = "."` above the first table in `localization.toml` if locale folders sit beside it. For a nested folder, use its [relative path](configuration.md#catalog-settings). |
| Runtime file loading reports a missing file | Check the working directory and the path relative to the manifest. Only `from_file` opens the TOML itself. See [Load external FTL files](runtime-loading.md#load-external-ftl-files). |
| Loading reports missing, duplicate or unexpected modules | Pass each logical path once, without a locale prefix. `from_modules` needs a complete language. Use `Hud::new` for just one leaf. |
| `load_all` reports missing languages | Supply every compiled locale. To keep only one language, use `from_modules` or `from_manifest`. |
| Changing `default-language` has no effect | Rebuild after changing the build-time TOML and pass `texts::Locale::default()` to the loader. If you edited a [runtime manifest](catalogs.md#loading-and-replacing-translations), read its startup language explicitly. |
| A locale inherits from an unexpected parent | [Check the automatic parent chain](locale-inheritance.md#why-did-a-parent-change) or set `parent` explicitly. |
| A translation appears despite `@translate=no` | Check whether the [filter selects this locale](translation-rules.md#localefiltertype). A [local definition wins](translation-rules.md#keep-the-original) even when the rule applies. |
| A locale filter seems to have no effect | Check the [target tag](translation-rules.md#match-a-locale-range) and [comment placement](translation-rules.md#handle-warnings-and-errors). |
| A regional entry is wrong or missing | [Inspect its origin](cli.md#find-the-source-of-a-message) and [repair the source file](../examples/regional-menu/README.md#repair-a-broken-translation). |
| A structured accessor panics after checked loading | Keep [`(Element)` markers outside select branches](errors.md#a-structured-message-panics-after-successful-validation). |
| An accessor fails after unchecked loading | Use the checked constructor to diagnose the mismatch. Skipping contract checks does not make incompatible messages valid. |

Changes to language folders, module paths or typed message contracts require a
rebuild. Compatible edits to external FTL can be loaded again without rebuilding.
Runtime loading has no automatic watcher, fallback or cross-file term import.
Your application decides when to replace or release each loaded module.

## A replacement file works for only some messages

Use `Menu::new(locale, bytes)` when the entire module must match. For an
external source that may lag behind the application, opt in per file with
`Menu::new_partial(locale, bytes)`. Its `texts::Partial<texts::Menu>` result
keeps the expected metadata available through descriptors. Inspect
`menu.report().issues()` for every incompatibility, including obsolete keys.

| Outcome | How to investigate |
| --- | --- |
| Loading returns `LoadError::Module` | Check encoding, syntax, nesting, duplicate definitions, cycles and unresolved references throughout the file. A nonempty schema needs at least one surviving message, and all survivors must pass a second check on the original bytes. Keep the previous version if loading failed. |
| `menu.dsc_settings().try_format()` returns `FormatError::Excluded` | Check the [original issue and affected messages](errors.md#inspect-an-excluded-message). A missing argument or attribute excludes the whole message and its callers, even through a term or an unselected branch. |
| A checked call returns `FormatError::Fluent` | Inspect the original formatting error with `l10n_error()`. Keep [structured markers at the top level](errors.md#a-structured-message-panics-after-successful-validation), including in updates. |

Test the rendered output of external files too. In `fluent-typed` 0.11.0,
moving a string argument into `NUMBER($name)` can leave the same set of
variables and functions and yield a successful string containing literal
`NUMBER()`. Use `NUMBER` for numeric arguments. Pass preformatted display
strings directly as `{ $name }`.
