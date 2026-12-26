## Typed errors

The standard `build.rs` remains unchanged: return `fluent_typed_codegen::build()`
from `main() -> std::process::ExitCode`. It prints readable diagnostics and returns
failure without a panic. Use `from_cargo()` when the caller needs to handle failures.

```no_run
fn main() -> Result<(), fluent_typed_codegen::BuildError> {
    fluent_typed_codegen::from_cargo()
}
```

`from_cargo`, `from_cargo_with`, `generate` and `generate_with` return `BuildError`.
Match variants to distinguish missing Cargo environment, configuration failures,
I/O, catalog/module mismatches, schema/reference problems and generation failures.
I/O errors retain the operation, native filesystem path and `std::io::Error`.
Upstream failures retain their module and original `fluent_typed::BuildError`.
A `BuildError::Validation` can group independent issues. Its report exposes
any retained input errors through `causes()`.

```rust
use fluent_typed_codegen::BuildError;

fn report(error: &BuildError) {
    match error {
        BuildError::Validation { report } => {
            eprint!("{}", report.render("check", None));
            for cause in report.causes() {
                eprintln!("input error: {cause}");
            }
        }
        BuildError::Io { operation, path, source } => {
            eprintln!("{operation} {} failed: {:?}", path.display(), source.kind());
        }
        BuildError::ModuleMismatch(details) => {
            eprintln!("{}: missing {:?}, extra {:?}", details.locale, details.missing, details.extra);
        }
        _ => eprintln!("{error}"),
    }
}
```

`Settings::from_manifest` and `CatalogConfig::parse` return `ConfigError`.
Its `InvalidField` variant identifies the field and distinguishes `Missing`,
`WrongType` and `Empty`; `InvalidPath` preserves the original `PathBuf` and a
`PathError` reason. Unknown top-level settings are ignored. During preparation,
`locales.<tag>` accepts only `inheritance` and `parent`. Invalid TOML retains the
original parser error and span. No filesystem access occurs in these parsers.

`LocalizationManifest` reports `ManifestError::Config { source }` for configuration
and logical-path failures, `RequiresLoader { origin }` for virtual addresses,
`Io` for filesystem failures, and `MissingModule` for absent embedded entries.
The error types implement `Display` and `std::error::Error`; `source()` exposes
underlying parser, configuration, I/O and upstream errors where available.

Applications using `?` with a compatible error type continue to propagate failures.
Replace explicitly declared `Result<_, String>` with the appropriate typed error,
or convert deliberately with `map_err(|error| error.to_string())` at an application
boundary. These changes concern configuration and host generation; generated
catalog constructors retain their existing `LoadError` API. Build-only types and
Rust syntax-generation dependencies remain behind `build`. The `runtime` feature
provides pinned Fluent re-exports; std-only manifest contracts need no dependencies.

## Repair a regional menu

Start from a fresh copy of the original four files in
[Prepare a regional menu](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/loading.md#prepare-a-regional-menu)
and follow its instructions to build the experimental command.
Run the commands in the application directory.
Remove only `.tooltip` from `assets/localizations/ftl/ru-KZ/menu.ftl` and
add two files under `assets/localizations/ftl`.

**`en/profile.ftl`**

```ftl
# $name (String) - Player name
welcome = Welcome, { $name }!
```

**`ru/profile.ftl`**

```ftl
welcome = Привет, { $who }!
```

Run `cargo fluent-codegen check`. It exits with an error and identifies both
edits. Paths below are shortened.

| File to fix | Expected by | Affected locales |
| --- | --- | --- |
| `ru-KZ/menu.ftl:1` lacks `play.tooltip` | `en/menu.ftl:4` | `ru-KZ` |
| `ru/profile.ftl:1:21` uses `$who` instead of `$name` | `en/profile.ftl:2` | `ru`, `ru-KZ` |

The second problem appears once because both locales use the same broken
definition. Restore the indented `.tooltip = Открыть` under `play`.
Keeping a local value requires its full set of attributes. Deleting the
entire local message would inherit both the parent value and tooltip.

```sh
cargo fluent-codegen check --locale ru-KZ --module menu.ftl
cargo fluent-codegen check --locale ru-KZ
```

The menu now passes. Checking the whole locale still fails on the profile.
Replace `$who` with `$name` in `ru/profile.ftl`. Keep the type annotation
in the English file.
Run `cargo fluent-codegen check` again. Both modules now pass. Rebuild
before loading this new module inventory.

### Return one source file

Give the translator the same version of `cargo-fluent-codegen`, the source
TOML and a snapshot of its locale directories. Specify the revision, target
locale and relative module path. In this example, edit only
`assets/localizations/ftl/ru-KZ/menu.ftl`. From the snapshot root, a
translator with the executable on `PATH` can check it without Cargo or Rust.

```sh
cargo-fluent-codegen --version
cargo-fluent-codegen check --catalog assets/localizations/localization.toml --locale ru-KZ --module menu.ftl
```

Return that one edited **source** file with its relative path and revision.
Keep exported files separate. The developer applies the edit to the matching
revision, repeats the same check and runs a full check before export.
If the original, parent set or generator changed, review the new origins and
recheck the edit against the current sources. Removing apparently unrelated
directories can change automatic parent selection.

### Choose the scope of a check

- `cargo fluent-codegen` defaults to `check`. It uses Cargo metadata to
  select the current package or workspace default members. Use repeated
  `-p NAME` or `--workspace` for other members. Packages referring to one
  catalog share a check. A group selection lists skipped packages without
  localization metadata. An explicitly selected unconfigured package or
  a selection with no catalogs fails. Use `--catalog FILE` on its own to
  bypass Cargo discovery. Checking does not run the application's build script.
- `--module` requires `--locale`. Use paths relative to the locale directory,
  such as `ui/menu.ftl`. Choose a path in the original, even for a fully
  inherited file. A check needs readable configuration, unambiguous locale
  identifiers, the original and the selected locale's parent chain.
  Even a complete local menu cannot
  hide a cycle in its chain. An independent cycle elsewhere can wait for
  a full check. A valid local replacement can avoid an invalid inherited
  definition.
- `tree`, `origins` and `copies` accept `--key` to show exact matches across
  modules. This filters the display only. `summary` counts messages by
  origin. Fix `Missing` or `Invalid` entries and rerun any `incomplete` report.
  `Unchecked` means there was no reliable decision. An unreadable original
  may even make the total unknown.
- `export --destination DIR` always checks one complete catalog. Select one
  package or TOML when the workspace has multiple catalogs. Validation
  failure writes no modules. A later I/O failure can leave a partial export.
  Discard it and retry in a fresh directory.

### Interpret warnings

A different translation of an excluded entry, such as `product = Новая орбита`,
stays visible. Check the cited source rule and local definition. Keep a
deliberate override or remove it to use the original. Equal templates stay
quiet. Comparison ignores comments and attribute order and preserves actual
text, references and selectors. Review `copies` before removing duplicates.

Use one attached block of ordinary `#` lines. For repeated directives the
last value wins with a warning. Every value must be valid. Remove blank
lines before the entry, supply a list with `@localeFilterType` and never
mix a locale filter with `@translate`. Directive names are case-sensitive.
Ordinary notes, group comments and type annotations do not set translation
policy.

During generation a change in direct parent produces a warning with the
old and new links, even if the displayed text is unchanged. This comparison
uses the last successful build of the same catalog in the same output
directory. A clean build has no baseline. Checks and exports leave it alone.
Cargo can replay a cached warning. Inspect `origins` and pin `parent` in TOML
if the new selection is unintended.

During translation review, check grammatical agreement and the meaning of
arguments passed to local terms. Structural validation cannot verify either.

<a name="known-upstream-limitations"></a>

## Known Issues

### A structured message panics after successful validation

With `fluent-typed` 0.10.1, moving an `(Element)` marker into a branch of a
Fluent select expression can cause a panic when you call the generated
method. Both `validate` and `new` can accept the translation. This affects
translations supplied at build time and external files replaced later.

For example, this source message defines two markers.

```ftl
# $icon (Element) - Icon
# -policy (Element) - Link
notice = { $icon } See { -policy }.
-policy = rules
```

**Working translation.** Keep both markers at the top level of the
message, preserving their names, kinds and order.

```ftl
notice = { $icon } См. { -policy }.
-policy = правила
```

**Translation that triggers a panic.** Here `{ -policy }` moves inside
the `[1]` variant.

```ftl
notice = { $icon } См. { 1 ->
   [1] { -policy }
  *[other] другое
    }.
-policy = правила
```

The selector always picks `[1]`. Both `validate` and `new` succeed, but
`msg_notice()` panics because it only recognizes markers at the top level.
Before shipping a translation pack, call the affected methods in a separate
test process using the files you plan to distribute.

### A message has no generated method

With `fluent-typed` 0.10.1, an argument used only through an indirect message
reference can leave a message without a generated accessor. Check build
warnings and compile a consumer that calls each required method. Prefer
passing annotated arguments directly to the message.

Generation fails if a translation removes a structured accessor available
in the original.

## Check a catalog from Rust

With the `build` feature, inspect the report even when the operation returns
`Ok`. An invalid report can contain multiple independent errors.

```no_run
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Path::new("assets/localizations/localization.toml");
    let menu = fluent_typed_codegen::check(catalog, Some("ru-KZ"), Some("menu.ftl"))?;
    print!("{}", menu.render("origins", Some("quit")));
    if !menu.is_valid() {
        return Err("menu check failed".into());
    }

    let all = fluent_typed_codegen::export(catalog, Path::new("delivery/ftl"))?;
    print!("{}", all.render("summary", None));
    if !all.is_valid() {
        return Err("catalog check failed".into());
    }
    Ok(())
}
```
