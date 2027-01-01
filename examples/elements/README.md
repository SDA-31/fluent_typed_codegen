# Place a key inside a translated prompt

The translator decides where the key goes. The application decides what to
show there. This example prints `[E]` in the terminal. A game could draw a
keycap at the same position.

Run the example from the repository root.

```sh
cargo run --locked --manifest-path examples/elements/Cargo.toml
```

```text
Press [E] to continue
Para continuar, pulsa [E].
```

## What does `msg_prompt()` return?

The [English source](assets/localizations/en/presentation/hud.ftl) marks
`$icon` as a place for the application to insert an element.

```ftl
# $icon (Element) - Inline icon supplied by the renderer.
prompt = Press { $icon } to continue
```

The [Spanish translation](assets/localizations/es/presentation/hud.ftl)
moves the marker to just before the period.

```ftl
prompt = Para continuar, pulsa { $icon }.
```

To see the result before drawing the key, add `println!("{prompt:?}");`
after the call to `msg_prompt()` in [main.rs](src/main.rs). The two locales
produce these values.

```text
Prompt { s0: "Press ", icon: ElementGap, s1: " to continue" }
Prompt { s0: "Para continuar, pulsa ", icon: ElementGap, s1: "." }
```

`s0` and `s1` hold the text on either side of the marker, including spaces
and punctuation. The `icon` field holds an empty marker called `ElementGap`.
In this example, the literal `[E]` in `println!` supplies the key.

```rust
println!("{}[E]{}", prompt.s0, prompt.s1);
```

## How does the annotation change the Rust API?

During the build, [build.rs](build.rs) calls the generator. `fluent-typed`
uses the type of `$icon` in the source language to generate the method.
Omitting the type fails the build. The short form `# $icon (Element)` is
enough. The description after the dash appears in your editor as method
documentation. Other languages can omit the comment and keep `{ $icon }`.

| Type in the source message | Rust call | Result |
| --- | --- | --- |
| `# $icon (Element)` | `hud.msg_prompt()` | Text on either side of a slot for a UI element |
| `# $icon (String)` | `hud.msg_prompt("[E]")` | A single string with the key already inserted |

Your editor may show `fn msg_prompt(&self) -> Prompt`. The generator
[re-exports the same type](../../docs/catalogs.md#typed-translation-scopes)
as `texts::presentation::HudPrompt`. The `Hud` prefix comes from `hud.ftl`.
Rust can infer the type in `let prompt = hud.msg_prompt();`.

## Check a replacement translation

Keep `{ $icon }` at the top level of the translation. Moving it into a
selector branch can pass validation and still cause `msg_prompt()` to
panic. Use `hud.dsc_prompt().try_format()` to handle a formatting failure.
On success you get the same `HudPrompt`, including its `icon` slot.

The full descriptor returns `fluent_typed::L10nError` on failure.
With [partial loading](../../docs/runtime-loading.md#use-an-older-translation),
the descriptor returns `fluent_typed_codegen::FormatError`. This example
has just one message. If the loader must exclude `prompt`, it rejects
the whole file because there is no other usable message.

The exported translation keeps the marker. There is no
[`@arg` comment](../../docs/cli.md#argument-types-in-exported-files)
for `$icon` because the Rust call takes no argument.

[Structured message limits](../../docs/errors.md#a-structured-message-panics-after-successful-validation) ·
[More examples](../../docs/README.md#run-an-example) · [MIT](LICENSE)
