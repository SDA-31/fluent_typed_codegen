# Format numbers and choose plural forms with ICU4X

The English translation displays `1 item left` for `1` and `1.0 items left`
for `1.0`. This example keeps the visible fraction when choosing a plural
form and formatting the number.

## Run the example

From the repository root, run the following command.

```sh
cargo run --locked --manifest-path examples/icu/Cargo.toml
```

The program prints four counts per language. The first two show how the
same inputs affect the wording and decimal separator.

| Input | [English](assets/localizations/en/numbers.ftl) | [Spanish](assets/localizations/es/numbers.ftl) |
| --- | --- | --- |
| `1` | 1 item left | Queda 1 elemento |
| `1.0` | 1.0 items left | Queda 1,0 elemento |

## Format an item count

In [main.rs](src/main.rs), each locale gets a `DecimalFormatter` and
cardinal `PluralRules`. The inner loop passes the same decimal to both.

```rust
let plural = plural_key(rules.category_for(amount));
let value = formatter.format_to_string(amount);
```

The call `msg_remaining(plural, value)` passes two strings. For `22`,
the example's `plural_key` helper returns `"other"` in English and `"few"`
in [Russian](assets/localizations/ru/numbers.ftl). The second argument
supplies the number that appears in the sentence.

The application declares its ICU4X dependencies in [Cargo.toml](Cargo.toml).
For native Fluent selectors, see the [test that passes numbers directly](tests/formatting.rs)
and [Numbers, plurals and RTL](../../docs/formatting.md).

[More examples](../../docs/README.md#run-an-example) · [MIT](LICENSE)
