# Generate Rust code in a directory you choose

Use this example to inspect the Rust API for a catalog or to call the
generator from your own build tool. For an application built with Cargo,
follow the [minimal example](../minimal/README.md). Its
[`build.rs`](../minimal/build.rs) lets Cargo choose the output directory.

## How the example is built

The generator's [Cargo.toml](../../Cargo.toml) registers [main.rs](main.rs)
as the `generate` example. It requires the `build` feature, which is enabled
by default. Keeping the file in the generator package lets Rustdoc include
the same source in the [API reference](../../docs/build.md#local-api-reference)
for `generate()`. Cargo excludes packages with their own `Cargo.toml` from
the published archive.

The other examples are applications with their own manifests and build
scripts. If you write a standalone tool like this one, enable `build` in
your tool's `[dependencies]` so its `main` can call `generate()`.

## Run the example

From the generator repository root, run the generator on the minimal
application's English and Spanish catalogs.

```sh
cargo run --locked --example generate -- examples/minimal target/generated
```

The first path points to the application directory containing
[`Cargo.toml`](../minimal/Cargo.toml). The second is a dedicated output
directory. The generator creates it if needed.

## Find the generated method

Open `target/generated/modules/presentation/hud/translations.rs` and
search for `msg_greeting`. Its `name` argument comes from `$name` in the
[English greeting](../minimal/assets/localizations/en/presentation/hud.ftl).
The application calls it as `msg_greeting("Ada")` in
[`main.rs`](../minimal/src/main.rs).

The command prints Cargo tracking lines followed by the output path.
To see the greeting on screen, [run the application](../minimal/README.md).

## Use your own catalog

Replace `examples/minimal` with your package directory. In the
[generator example](main.rs), `Settings::from_manifest` reads the catalog
path from `[package.metadata.localization]`. The call to `generate` checks
the translations and writes the [generated files](../../docs/build.md#outputs-and-indexing).
Use the output only after the command succeeds.

[Build configuration](../../docs/build.md#custom-build-tooling) ·
[More examples](../../docs/README.md#run-an-example) · [MIT](../../LICENSE)
