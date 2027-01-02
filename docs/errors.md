## Typed errors

The standard `build.rs` remains unchanged: return `fluent_typed_codegen::build()`
from `main() -> std::process::ExitCode`. It prints readable diagnostics and returns
failure without a panic. Use `try_build()` when the caller needs to handle failures.

```no_run
fn main() -> Result<(), fluent_typed_codegen::BuildError> {
    fluent_typed_codegen::try_build()
}
```

`try_build`, `try_build_with_extension`, `generate` and `generate_with_extension` return `BuildError`.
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
`WrongType` and `Empty`. `InvalidPath` preserves the original `PathBuf` and a
`PathError` reason.

For `RemovedLanguagesDirectory`, rename `languages-directory` to
`translations-directory`. For `ConflictingDirectories`, both keys are present.
Remove `languages-directory` and keep the intended path under `translations-directory`.

Unknown top-level settings are ignored. During preparation,
`locales.<tag>` accepts only `inheritance` and `parent`. Invalid TOML retains the
original parser error and span. No filesystem access occurs in these parsers.

`LocalizationManifest::from_package` checks the package-relative `.toml`
path and returns `ConfigError` directly if the path is invalid.

`LocalizationManifest::parse`, `from_file` and module reads report configuration
and logical-path failures as `ManifestError::Config { source }`. Reads can also
return `RequiresLoader { origin }` for virtual addresses, `Io` for filesystem
failures and `MissingModule` for absent embedded entries.
The error types implement `Display` and `std::error::Error`; `source()` exposes
underlying parser, configuration, I/O and upstream errors where available.

Applications using `?` with a compatible error type continue to propagate failures.
Replace explicitly declared `Result<_, String>` with the appropriate typed error,
or convert deliberately with `map_err(|error| error.to_string())` at an application
boundary. Build-only types and
Rust syntax-generation dependencies remain behind `build`. The `runtime` feature
provides pinned Fluent re-exports; std-only manifest contracts need no dependencies.

## Inspect a module error

Log `error` with `Display` for the locale, path and first failing stage. For a
message that expects `$name (String)` in `title.tooltip`, these incoming bytes
identify a different variable on line 2.

```ftl
title = Perfil
    .tooltip = ¡Hola, { $who }!
```

A checked constructor reports `es/profile.ftl`, `title.tooltip`, the expected
argument and the position of `$who`. Ranges refer to the received UTF-8 bytes.
The CLI traces authored sources separately, before inheritance.

```ignore
fn report(error: &texts::LoadError) {
    eprintln!("{error}");
    if let Some(encoding) = error.utf8_error() {
        eprintln!("Invalid UTF-8 at byte {}", encoding.valid_up_to());
    }
}
```

| Method | What it preserves |
| --- | --- |
| `schema_error()` | Borrowed `SchemaError`. For `Mismatches`, each entry links to the descriptor's static `info` when the key is known. |
| `l10n_error()` | Borrowed `fluent_typed::L10nError`, including the full list of contract violations. |
| `utf8_error()` | A copy of the UTF-8 diagnostic for both checked and unchecked construction. |

`validate` has no selected locale. Constructors supply the requested locale.
File read failures retain the `ManifestError` and underlying I/O cause through
`std::error::Error::source`. A missing key has no invented source position.

## Inspect an excluded message

On a partial view, `try_format` checks availability before converting the
arguments. If `status` references `banner` and `banner` references a broken
`welcome`, a call to `status` returns `FormatError::Excluded(request)`.
The request gives the module path, requested key and optional attribute.
Iterate over `request.issues()` for the related causes only. An issue
identifies the original key, affected messages, a UTF-8 range when known,
and the typed `ModuleLoadError`. The view's `report()` covers the whole file.

Full descriptors return `Result<T, L10nError>`. Partial descriptors return
`Result<T, FormatError>` with the same successful result. A function
returning `FormatError` can use `?` with either call. Match the variant to
distinguish an exclusion from a formatting failure. Both variants can have
a Fluent cause, including a validation error within an exclusion.

## Diagnose a translation

- [Trace a message to its FTL file](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/cli.md#find-the-source-of-a-message)
  to see the selected parent and source rule.
- [Repair a broken translation](https://github.com/SDA-31/fluent_typed_codegen/blob/main/examples/regional-menu/README.md#repair-a-broken-translation)
  shows a missing tooltip and a mismatched argument in the same check.
- [Interpret translation warnings](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/translation-rules.md#handle-warnings-and-errors)
  or [investigate a parent change](https://github.com/SDA-31/fluent_typed_codegen/blob/main/docs/locale-inheritance.md#why-did-a-parent-change).

<a name="known-upstream-limitations"></a>

## Known Issues

### A structured message panics after successful validation

With `fluent-typed` 0.11.0, moving an `(Element)` marker into a branch of a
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
`msg_notice()` and `dsc_notice().format()` panic because the generated
accessor only recognizes markers at the top level. To handle this case,
call `menu.dsc_notice().try_format()`. For this translation it returns
`Err(L10nError::Format { .. })`. See [Handle a formatting error](catalogs.md#handle-a-formatting-error).

Before shipping a translation pack, call the affected methods in a separate
test process using the files you plan to distribute.

### A message has no generated method

Starting with `fluent-typed` 0.11.0, a message inherits the arguments
of the messages it references. Here both `msg_greeting("Ada")` and
`msg_welcome("Ada")` work.

```ftl
# $name (String)
greeting = Hello, { $name }!
welcome = { greeting } Welcome back.
```

If two references require different types for the same argument,
`fluent-typed` skips the caller's method. The build and
`cargo fluent-codegen check` report `welcome: missing typed accessor`
for this example.

```ftl
# $count (String)
label = { $count }
# $count (Number)
total = { $count }
welcome = { label } { total }
```

Give the display string its own name, such as `$display`, in the
annotation and all translations of `label`. Keep `$count` for the number.

Generation fails if a translation removes a structured accessor available
in the original.

## Check a catalog from Rust

With the `build` feature, inspect the report even when the operation returns
`Ok`. An invalid report can contain multiple independent errors.

```no_run
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Path::new("assets/localizations/localization.toml");
    let menu = fluent_typed_codegen::check(catalog, Some("es-MX"), Some("menu.ftl"))?;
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
