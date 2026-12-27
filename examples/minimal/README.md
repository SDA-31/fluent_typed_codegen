# A typed greeting

Run this example from the repository root.

```sh
cargo run --locked --manifest-path examples/minimal/Cargo.toml
```

The program prints `Hello, Ada!`. Add `default-language = "es"` to
[localization.toml](assets/localizations/localization.toml) and run it again
to see `¡Hola, Ada!`.

[build.rs](build.rs) generates a method for the `greeting` message in
[English](assets/localizations/en/presentation/hud.ftl) and
[Spanish](assets/localizations/es/presentation/hud.ftl).
[main.rs](src/main.rs) loads the startup language from the embedded
translations and calls `msg_greeting("Ada")`.

[Get Started](../../README.md#get-started) · [More examples](../../docs/README.md#run-an-example) · [MIT](LICENSE)
