# Cargo CLI reference

`cargo fluent-codegen` checks a catalog, explains where translations come
from and exports complete FTL files. The command is **experimental** in
0.4.0. A normal `cargo build` already checks and prepares your translations.

| Task | Command |
| --- | --- |
| [Validate a catalog](#check-a-catalog) | `cargo fluent-codegen check` |
| [Inspect all entries](#find-the-source-of-a-message) | `cargo fluent-codegen tree` |
| [Find the definition of a key](#find-the-source-of-a-message) | `cargo fluent-codegen origins --key quit` |
| [Review duplicate translations](#review-copies-and-count-messages) | `cargo fluent-codegen copies` |
| [Count messages by origin](#review-copies-and-count-messages) | `cargo fluent-codegen summary` |
| [Prepare files for distribution](#export-complete-files) | `cargo fluent-codegen export --destination delivery` |
| [Check a translator's copy without Cargo](#check-without-cargo) | `cargo-fluent-codegen check --catalog localization.toml` |

Use `check --allow-untyped-arguments` if the application calls
`CatalogBuildOptions::allow_untyped_arguments()`. The CLI reads the manifest
and FTL files directly. It never runs the application's build script.
This flag applies only to `check`. An invalid type annotation still fails
the check. If the generator cannot identify exactly one typed method for a
message value or attribute, `check`, `export` and the application build fail.
Use `origins` to trace the definition even when the method is unavailable.
See [missing methods](errors.md#a-message-has-no-generated-method).

## Build the command

Use a generator checkout matching the version in your application. From
the repository root, run these commands in a POSIX shell.

```sh
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --locked --features cli --bin cargo-fluent-codegen
export PATH="$CARGO_TARGET_DIR/debug:$PATH"
cargo fluent-codegen --version
```

This adds the executable to the current shell's `PATH`. In PowerShell,
run the same `cargo build` command and add the directory containing
`cargo-fluent-codegen.exe` to `$env:PATH` for your session.
Use `cargo fluent-codegen --help` to see the available options.

Run the remaining Cargo commands from your application directory. To try
them on the [regional menu](../examples/regional-menu/README.md), run
`cd examples/regional-menu` from the generator repository root.

## Check a catalog

```sh
cargo fluent-codegen check
cargo fluent-codegen check --locale es-MX
cargo fluent-codegen check --locale es-MX --module menu.ftl
```

With no subcommand, `cargo fluent-codegen` runs `check`. A successful
check exits with zero. Warnings allow success. Errors return a nonzero
status. Checking reads the source files without running `build.rs`.

| Input selection | What gets checked |
| --- | --- |
| No input option | Current Cargo package or workspace default members |
| `-p NAME` or `--package NAME` | Named package. Repeat to select several. |
| `--workspace` | All workspace members |
| `--catalog FILE` | One `localization.toml`, bypassing Cargo discovery |

Choose one input method. Packages sharing a catalog share a check.
A group selection lists skipped packages without localization metadata.
An explicitly named unconfigured package or a selection with no catalogs fails.
In `Cargo.toml`, `[package.metadata.localization]` uses the key `manifest`.
The standalone command still takes `--catalog` followed by the TOML path.

By default the command checks the whole catalog. `--locale TAG` limits the
check to one locale and its dependencies. Add `--module PATH` to narrow
it to a single module. Use the source module path relative to the language
folder, such as `ui/menu.ftl`, even if the target inherits the entire file.

A scoped check still needs readable settings, unambiguous locale names, the
source and a valid parent chain. A cycle in that chain fails even if the
module is fully local. An unrelated cycle or an invalid parent entry
replaced locally can escape a scoped check. Run a full check before delivery.

## Find the source of a message

```sh
cargo fluent-codegen origins --locale es-MX --key quit
```

In the regional menu, the relevant line looks like this, with the path shortened.

```text
es-MX/menu.ftl quit Inherited …/es/menu.ftl:3 [es-MX -> es]
```

Paths here start at `assets/localizations/`. Edit `es/menu.ftl` on line 3
to change the shared wording. To change only `es-MX`, add `quit` to
`es-MX/menu.ftl`.

`tree` and `origins` currently show the same parent links and entry details.
`Local` means the target defines the entry. `Inherited` names a parent.
`Original` points to the source template selected by a
[translation rule](translation-rules.md). When a rule applies, `rule:`
points to the last `@localeFilterList` line for a filtered rule or to the
`@translate` line for an unfiltered one.

`--key KEY` filters the output of `tree`, `origins` and `copies` by exact FTL
identifier across matching modules. It leaves the validation scope intact.

## Review copies and count messages

```sh
cargo fluent-codegen copies --key quit
cargo fluent-codegen summary --locale es-MX
```

`copies` lists explicit entries equivalent to what would replace them
if removed. The report includes locales in the checked scope that inherit
each copy. A copy can intentionally preserve wording when a parent changes.

`summary` counts each expected message once. Terms and attributes add no
extra messages. Fix `Missing` and `Invalid` entries. `Unchecked` means the
generator could not decide. An unreadable source can leave the total
unknown. Rerun an `incomplete` report after fixing the input.

## Export complete files

```sh
cargo fluent-codegen export --destination delivery
```

Choose a **new or empty directory** outside the translation source
directory and build output. Export validates one full catalog. Select a single package or
`--catalog FILE` when the workspace contains several catalogs. Scope and
key filters are unavailable for export.

The output contains only complete FTL files at `<locale>/<module>.ftl`.
For example, `delivery/es-MX/menu.ftl` contains the inherited messages
and can be loaded alone. If the application calls `LocalizationManifest::from_file`,
also ship the TOML. With `translations-directory = "."`, place it in
`delivery/` beside the language folders. With [`texts::manifest()`](runtime-loading.md#load-external-ftl-files),
ship only the FTL files in the layout selected at build time.

Before writing files, the CLI checks every method and its argument types.
A validation failure leaves the destination untouched. A later I/O error
can leave a partial export. Discard it and retry in a fresh directory.
After a parent changes, export again and ship the affected regional files together.
[Check the new translations against an existing build](../examples/regional-menu/README.md#test-an-update-with-the-same-executable)
before distribution.

## Argument types in exported files

Keep source annotations such as `# $name (String)` in the original FTL.
The generator adds `@arg` comments to prepared files only. The following
export records two arguments, one for the value and one for its tooltip.

```ftl
# @arg $name (String)
# @arg .tooltip $count (Number)
title = Welcome, { $name }!
    .tooltip = { $count ->
        [one] One notification
       *[other] Several notifications
    }
```

The names come from Fluent. The types are `String`, `Number`, `Bool` and
`Value`. Inferred arguments and arguments received through a message
reference also appear. An [`Element` marker](../examples/elements/README.md)
creates a slot in the result, so it has no argument comment.

When you check or export files that already contain `@arg`, the generator
reads lines starting with `@arg` in the `#` comment attached to a message.
A blank line detaches a comment. A group comment (`##`) or a mention of
`@arg` inside a sentence has no effect.

| Existing comment | Result |
| --- | --- |
| One matching type | The export keeps one copy. |
| `# @arg $name — player name` | The command warns with the file and line. The export keeps the explanation and adds the missing typed comment. |
| Duplicate mark for one argument, unknown argument or attribute, or wrong type | Validation fails. Check the named message and its signature before exporting again. |

With the same settings and inputs, the export, embedded modules and
`CatalogSchema::bytes` supply identical bytes. Export leaves the sources
unchanged. [Checked loading](runtime-loading.md#validate-without-keeping-a-catalog)
also verifies the types in a replacement file and accepts older files
without these comments if they pass the other checks.

## Check without Cargo

Give the translator the matching `cargo-fluent-codegen` executable and
a copy of the TOML and locale directories. From the folder containing
`localization.toml` they can run the binary directly, without Cargo or Rust.
These commands assume the executable is on `PATH`. If it is in the same
folder as the TOML, use `./cargo-fluent-codegen` in a POSIX shell.

```sh
cargo-fluent-codegen --version
cargo-fluent-codegen check --catalog localization.toml --locale es-MX --module menu.ftl
```

The version identifies the executable running the check. Agree on the
source revision, target locale and module path separately. See
[Return one source file](../examples/regional-menu/README.md#return-one-source-file)
for the review workflow. To integrate checks into your own tool, use
[`check` and `export` from Rust](errors.md#check-a-catalog-from-rust).
