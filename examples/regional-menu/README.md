# A regional menu with two local changes

The Russian menu says `Играть` and calls a mulberry `шелковица`. The
`ru-KZ` menu uses `Начать` and `тутовник`. Its translator only needs to
supply one button with a tooltip and one term.

From the root of this repository, run the example with Rust 1.95 or newer.

```sh
cargo run --locked --manifest-path examples/regional-menu/Cargo.toml
```

```text
Orbit
Начать — Открыть
Выход
Привет, Ada!
Урожай: тутовник
```

The example embeds the translations. You can run it without the CLI or
any changes to your application. The output above omits the invisible
isolation marks around `Ada`.

[Where each line comes from](#where-each-line-comes-from) ·
[Parent settings](#try-the-parent-settings) ·
[File loading](#load-a-menu-from-disk) ·
[Updates](#test-an-update-with-the-same-executable) ·
[Fixes](#repair-a-broken-translation) ·
[Translator handoff](#return-one-source-file)

## Where each line comes from

[`localization.toml`](assets/localizations/localization.toml) sets English
as the source, Russian as the parent of `ru-KZ` and `ru-KZ` as the startup
locale. Compare the [English original](assets/localizations/en/menu.ftl),
[Russian translation](assets/localizations/ru/menu.ftl) and
[regional overrides](assets/localizations/ru-KZ/menu.ftl).

| Output | Why it appears |
| --- | --- |
| Orbit | English marks `product` with [`@translate=no`](../../docs/translation-rules.md#keep-the-original). Both other files omit it. |
| Начать — Открыть | The region defines `play` and its `.tooltip` together. The program prints them side by side. |
| Выход | The region omits `quit`, so the build takes the Russian definition. |
| Привет, Ada! | The inherited `welcome` uses the name passed by [`main.rs`](src/main.rs). |
| Урожай: тутовник | Russian supplies `harvest = Урожай: { -berry }`. Fluent resolves `-berry` from the regional file. |

[`build.rs`](build.rs) prepares a complete menu for each locale. At runtime
the program reads just the selected menu. To try an edit, change `-berry`
in the regional file and run the same command again. Only the last line
changes. Restore the original spelling before running the example tests.

## Try the parent settings

For the remaining exercises, [build the CLI](../../docs/cli.md#build-the-command)
and work in `examples/regional-menu` in a copy of the checkout. Start each
section with the original example files.

```sh
cargo fluent-codegen origins --locale ru-KZ --key quit
cargo fluent-codegen summary --locale ru-KZ
```

The first command points to `assets/localizations/ru/menu.ftl:3`. The
second counts one local, three inherited and one original message.
The tooltip and term add no messages to the total.

1. In [the TOML](assets/localizations/localization.toml), remove `parent = "ru"`
   but leave `[locales.ru-KZ]`. Automatic selection still finds `ru`.
   Repeat the first command to see the link.
2. Add `inheritance = "root"` to that table and run `cargo fluent-codegen check`.
   The missing `quit`, `welcome` and `harvest` now cause errors. The source
   rule still supplies `product`. Restore the original table.
3. Add `quit = Выход` to `assets/localizations/ru-KZ/menu.ftl`. Run
   `cargo fluent-codegen copies --key quit` and repeat the summary. It now
   counts two local, two inherited and one original message. This copy
   keeps its wording even if `ru` changes.

See [Locale inheritance](../../docs/locale-inheritance.md) for choosing
between `automatic`, `root` and `explicit` in a larger project.

## Load a menu from disk

In `examples/regional-menu`, use the [CLI](../../docs/cli.md#build-the-command)
to [export complete files](../../docs/cli.md#export-complete-files) to a fresh directory.

```sh
cargo fluent-codegen export --destination delivery
cargo run --locked -- delivery/ru-KZ/menu.ftl
```

Compare `delivery/ru-KZ/menu.ftl` with the three-line regional source.
The export contains all five messages and the term. The product comment
remains, and the processed directive is gone. The output matches the
embedded run. With a path argument, [`main.rs`](src/main.rs) passes
that file to `Menu::new`. The executable needs only the regional file.
An unreadable or incompatible file returns an error.

## Test an update with the same executable

In `examples/regional-menu`, start with the original catalog and the
[CLI on your PATH](../../docs/cli.md#build-the-command). Build once, then
run the saved binary directly so Cargo cannot rebuild it against the new
sources. The commands below use a POSIX shell.

```sh
cargo build --locked --target-dir target
cargo fluent-codegen export --destination baseline
./target/debug/regional-menu baseline/ru-KZ/menu.ftl
```

1. Change `quit = Выход` to `quit = Выйти` in `assets/localizations/ru/menu.ftl`.
   Export again with `cargo fluent-codegen export --destination wording`.
   Run `./target/debug/regional-menu wording/ru-KZ/menu.ftl`. The same binary
   now prints `Выйти`.
2. Rename `$name` to `$player` in the English annotation and in the English
   and Russian `welcome` messages. Run
   `cargo fluent-codegen export --destination renamed`. The new sources
   agree, so the export succeeds.
3. Run `./target/debug/regional-menu renamed/ru-KZ/menu.ftl`. The old binary
   rejects `welcome` because it still expects `$name`. Rebuild the application
   to adopt the new contract.

A compatible update can ship as a file. To change embedded text, rebuild
the executable. For more than one module, use
[`Translations::validate_modules`](../../docs/runtime-loading.md#validate-without-keeping-a-catalog)
to check the full set with the deployed schema.

## Repair a broken translation

In a fresh copy of `examples/regional-menu`, delete only the `.tooltip`
line from `assets/localizations/ru-KZ/menu.ftl`. Add these two files.

**`assets/localizations/en/profile.ftl`**

```ftl
# $name (String) - Player name
welcome = Welcome, { $name }!
```

**`assets/localizations/ru/profile.ftl`**

```ftl
welcome = Привет, { $who }!
```

Run [`cargo fluent-codegen check`](../../docs/cli.md#build-the-command). It reports both errors together.

| File to fix | Expected by | Affected locales |
| --- | --- | --- |
| `ru-KZ/menu.ftl:1` lacks `play.tooltip` | `en/menu.ftl:4` | `ru-KZ` |
| `ru/profile.ftl:1:21` uses `$who` instead of `$name` | `en/profile.ftl:2` | `ru`, `ru-KZ` |

The profile error appears once because both locales share a definition.
Restore the indented `.tooltip = Открыть` line under `play`. Alternatively,
remove the whole local `play` message to inherit the Russian button and tooltip.

```sh
cargo fluent-codegen check --locale ru-KZ --module menu.ftl
cargo fluent-codegen check --locale ru-KZ
```

The first check passes. The second still reports the profile. Replace
`$who` with `$name` in `ru/profile.ftl` and run `cargo fluent-codegen check`
again. Both modules now pass. Rebuild before using the added module.

## Return one source file

Send the translator the matching CLI executable and a snapshot of
`assets/localizations/`. Agree on the source revision and ask for edits
only to `ru-KZ/menu.ftl`. Keeping other folders in the snapshot preserves
automatic parent selection.

The translator can [check the menu without Cargo](../../docs/cli.md#check-without-cargo)
and return that one source file with its relative path and revision.
Apply it to the matching sources. Repeat the scoped check, then check the whole
catalog before export. If a parent, the original or the generator has changed,
review the origins again. Keep delivery files separate from translator edits.
