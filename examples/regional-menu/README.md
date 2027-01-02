# A regional menu with two local changes

The game tells players they harvested potatoes. The Spanish menu says
`Has cosechado patatas.` In Mexican Spanish, the same line reads
`Has cosechado papas.` The translator changes one term and reuses
the entire sentence. The only other change is the Play button and its tooltip.

From the root of this repository, run the example with Rust 1.95 or newer.

```sh
cargo run --locked --manifest-path examples/regional-menu/Cargo.toml
```

```text
Orbit
Empezar — Jugar una partida
Salir
¡Hola, Ada!
Has cosechado papas.
```

The example embeds the translations. You can run it without the CLI or
any changes to your application. The output above omits the invisible
isolation marks around `Ada`.

[Where each line comes from](#where-each-line-comes-from) ·
[Locale filters](#filter-the-product-name) ·
[Parent settings](#try-the-parent-settings) ·
[File loading](#load-a-menu-from-disk) ·
[Argument types](#check-the-exported-argument) ·
[Updates](#test-an-update-with-the-same-executable) ·
[Fixes](#repair-a-broken-translation) ·
[Translator handoff](#return-one-source-file)

## Where each line comes from

[`localization.toml`](assets/localizations/localization.toml) sets English
as the source, Spanish as the parent of `es-MX` and `es-MX` as the startup
locale. Compare the [English original](assets/localizations/en/menu.ftl),
[Spanish translation](assets/localizations/es/menu.ftl) and
[regional overrides](assets/localizations/es-MX/menu.ftl).

| Output | Why it appears |
| --- | --- |
| Orbit | The [product filter](#filter-the-product-name) keeps the English name in `es-MX` even though `es` defines `Órbita`. |
| Empezar — Jugar una partida | The region defines `play` and its `.tooltip` together. The program prints them side by side. |
| Salir | The region omits `quit`, so the build takes the Spanish definition. |
| ¡Hola, Ada! | The inherited `welcome` uses the name passed by [`main.rs`](src/main.rs). |
| Has cosechado papas. | The region inherits `harvest` from `es` and supplies its own term, `-crop = papas`. |

[`build.rs`](build.rs) prepares a complete menu for each locale. At runtime
the program reads just the selected menu. Remove `-crop = papas` from the
regional file and run the same command again. Only the last line changes
to `Has cosechado patatas.` Restore the term before running the tests.

## Filter the product name

The [English menu](assets/localizations/en/menu.ftl) keeps the original
name only for Mexican Spanish.

```ftl
# @translate=no
# @localeFilterType=include
# @localeFilterList=es-MX
product = Orbit
```

The [same `msg_product()` call](tests/menu.rs) returns `Órbita` in `es`
and `Orbit` in `es-MX`. To let the region inherit the Spanish name,
change `include` to `exclude` and the list to `es`. Now Spanish and its regional variants use ordinary
translations. Run the example again and the first line changes to `Órbita`.

Restore the original directives before continuing.
See [all four combinations](../../docs/translation-rules.md#localefiltertype).

## Try the parent settings

For the remaining exercises, [build the CLI](../../docs/cli.md#build-the-command)
and work in `examples/regional-menu` in a copy of the checkout. Start each
section with the original example files.

```sh
cargo fluent-codegen origins --locale es-MX --key quit
cargo fluent-codegen summary --locale es-MX
```

The first command points to `assets/localizations/es/menu.ftl:3`. The
second counts one local, three inherited and one original message.
The tooltip and term add no messages to the total.

1. In [the TOML](assets/localizations/localization.toml), remove `parent = "es"`
   but leave `[locales.es-MX]`. Automatic selection still finds `es`.
   Repeat the first command to see the link.
2. Add `inheritance = "root"` to that table and run `cargo fluent-codegen check`.
   The missing `quit`, `welcome` and `harvest` now cause errors. The source
   rule still supplies `product`. Restore the original table.
3. Add `quit = Salir` to `assets/localizations/es-MX/menu.ftl`. Run
   `cargo fluent-codegen copies --key quit` and repeat the summary. It now
   counts two local, two inherited and one original message. This copy
   keeps its wording even if `es` changes.

See [Locale inheritance](../../docs/locale-inheritance.md) for choosing
between `automatic`, `root` and `explicit` in a larger project.

## Load a menu from disk

In `examples/regional-menu`, use the [CLI](../../docs/cli.md#build-the-command)
to [export complete files](../../docs/cli.md#export-complete-files) to a fresh directory.

```sh
cargo fluent-codegen export --destination delivery
cargo run --locked -- delivery/es-MX/menu.ftl
```

Compare `delivery/es-MX/menu.ftl` with the three-line regional source.
The export contains all five messages and the term. The product comment
remains, and all three processed directives are gone. The output matches the
embedded run. With a path argument, [`main.rs`](src/main.rs) passes
that file to `Menu::new`. The executable needs only the regional file.
An unreadable or incompatible file returns an error.

## Check the exported argument

Open `delivery/es-MX/menu.ftl` from the previous step. The greeting comes
from Spanish. Its argument type comes from the generated method.

```ftl
# @arg $name (String)
welcome = ¡Hola, { $name }!
```

Save the regional source and export again to a different directory.
In a POSIX shell, both comparisons should produce no output.

```sh
cp assets/localizations/es-MX/menu.ftl original-menu.ftl
cargo fluent-codegen export --destination repeated
diff -r delivery repeated
diff original-menu.ftl assets/localizations/es-MX/menu.ftl
```

To try a conflict, add `# @arg $name (Number)` immediately above
`welcome` in `assets/localizations/es/menu.ftl`. Run
`cargo fluent-codegen check`. The error identifies `welcome` and `$name`,
with `String` expected and `Number` found. Running
`cargo fluent-codegen export --destination invalid` also fails, before
creating the directory. Remove the line you added. Leave the original
English `# $name (String)` annotation in place.
See [argument types in exported files](../../docs/cli.md#argument-types-in-exported-files)
for attributes, repeated comments and older packs.

## Test an update with the same executable

In `examples/regional-menu`, start with the original catalog and the
[CLI on your PATH](../../docs/cli.md#build-the-command). Build once, then
run the saved binary directly so Cargo cannot rebuild it against the new
sources. The commands below use a POSIX shell.

```sh
cargo build --locked --target-dir target
cargo fluent-codegen export --destination baseline
./target/debug/regional-menu baseline/es-MX/menu.ftl
```

1. Change `quit = Salir` to `quit = Salir del juego` in `assets/localizations/es/menu.ftl`.
   Export again with `cargo fluent-codegen export --destination wording`.
   Run `./target/debug/regional-menu wording/es-MX/menu.ftl`. The same binary
   now prints `Salir del juego`.
2. Rename `$name` to `$player` in the English annotation and in the English
   and Spanish `welcome` messages. Run
   `cargo fluent-codegen export --destination renamed`. The new sources
   agree, so the export succeeds.
3. Run `./target/debug/regional-menu renamed/es-MX/menu.ftl`. The old binary
   rejects `welcome` because it still expects `$name`. Run
   `cargo build --locked --target-dir target` and run the executable
   again with `renamed/es-MX/menu.ftl`.
   The new binary accepts `$player`. The call `msg_welcome("Ada")` still
   passes a single string.

A compatible wording change can ship as a file. Applications that select
an [external language](../../docs/runtime-loading.md#install-a-language-after-the-build)
can also load a new locale without recompiling. This example always uses
the startup locale, even when you pass a path. Rebuild to change that
default, the embedded text or the compiled signature. For multiple modules, use
[`Translations::validate_modules`](../../docs/runtime-loading.md#validate-without-keeping-a-catalog)
to check the full set with the deployed schema.

## Repair a broken translation

In a fresh copy of `examples/regional-menu`, delete only the `.tooltip`
line from `assets/localizations/es-MX/menu.ftl`. Add these two files.

**`assets/localizations/en/profile.ftl`**

```ftl
# $name (String) - Player name
welcome = Welcome, { $name }!
```

**`assets/localizations/es/profile.ftl`**

```ftl
welcome = ¡Hola, { $who }!
```

Run [`cargo fluent-codegen check`](../../docs/cli.md#build-the-command). It reports both errors together.

| File to fix | Expected by | Affected locales |
| --- | --- | --- |
| `es-MX/menu.ftl:1` lacks `play.tooltip` | `en/menu.ftl:6` | `es-MX` |
| `es/profile.ftl:1:20` uses `$who` instead of `$name` | `en/profile.ftl:2` | `es`, `es-MX` |

The profile error appears once because both locales share a definition.
Restore the indented `.tooltip = Jugar una partida` line under `play`. Alternatively,
remove the whole local `play` message to inherit the Spanish button and tooltip.

```sh
cargo fluent-codegen check --locale es-MX --module menu.ftl
cargo fluent-codegen check --locale es-MX
```

The first check passes. The second still reports the profile. Replace
`$who` with `$name` in `es/profile.ftl` and run `cargo fluent-codegen check`
again. Both modules now pass. Rebuild before using the added module.

## Return one source file

Start with the original sources in `examples/regional-menu`. Save the
current executable with `cargo build --locked --target-dir target`.
Send the translator the matching CLI executable and a snapshot of
`assets/localizations/`, including the TOML and all locale directories.
Agree on the source revision and the editable path `es-MX/menu.ftl`.
Keeping all locales in the snapshot preserves automatic parent selection.

### Translator

From the folder containing `localization.toml`, use
the [standalone CLI](../../docs/cli.md#check-without-cargo) to trace `quit`.

```sh
cargo-fluent-codegen origins --catalog localization.toml --locale es-MX --key quit
```

The report points to `es/menu.ftl:3`. To change only the Mexican menu,
add `quit = Salir del juego` to `es-MX/menu.ftl`. Check the edited file.

```sh
cargo-fluent-codegen check --catalog localization.toml --locale es-MX --module menu.ftl
```

Return only `es-MX/menu.ftl` with its relative path and the agreed revision.

### Developer

Apply the file at `assets/localizations/es-MX/menu.ftl`.
If the original, a parent or the generator changed, review the origins
again. Check the menu and then the whole catalog before exporting.

```sh
cargo fluent-codegen check --locale es-MX --module menu.ftl
cargo fluent-codegen check
cargo fluent-codegen export --destination reviewed
./target/debug/regional-menu reviewed/es-MX/menu.ftl
```

The saved binary now prints `Salir del juego`. The shared Spanish source
still says `Salir`. Distribute the complete file under `reviewed/` and
keep the translator's shorter source for future edits.
