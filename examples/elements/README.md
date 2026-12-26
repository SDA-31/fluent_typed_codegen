# Place a key inside a translated prompt

Run this example from the repository root.

```sh
cargo run --locked --manifest-path examples/elements/Cargo.toml
```

```text
Press [E] to continue
Para continuar, pulsa [E].
```

In the [English message](assets/localizations/en/presentation/hud.ftl),
`$icon` is marked as an `(Element)`. The [Spanish translation](assets/localizations/es/presentation/hud.ftl)
places the same element near the end of the sentence.

In [main.rs](src/main.rs), `msg_prompt()` returns a `HudPrompt` with the
text before the element in `s0` and the text after it in `s1`. This console
example prints `[E]` between them. A graphical application could put a key
icon there.

[Structured message limits](../../docs/errors.md#a-structured-message-panics-after-successful-validation) ·
[More examples](../../docs/README.md#run-an-example) · [MIT](LICENSE)
