# Numbers, plurals and RTL

In English, the [example's tests](../examples/minimal/tests/unit/catalog.rs)
produce `1 item left` for `1` and `1.0 items left` for `1.0`. The values are
numerically equal, but the visible fraction changes the plural category.
Keep that precision until you have both the display text and the category.

[Run the ICU4X example](../examples/minimal/README.md#run-the-example) ·
[Follow the Rust code](../examples/minimal/README.md#format-an-item-count)

## Choose a selector

| What the translation needs | What to pass to Fluent |
| --- | --- |
| A number inside a sentence | A localized string such as `1,5` |
| Wording that follows the displayed precision | A category such as `one` or `other` and the localized string |
| An exact numeric match such as `[0]` | A native numeric selector and, if displayed, a separate localized string |

Fluent matches a string selector against literal keys such as `[one]` or
`[few]`. A string containing `"1"` cannot select the numeric key `[1]`.
Each translation can supply its own branches. If a category is missing,
Fluent uses the starred default. Compare the `remaining` and `native`
messages in [numbers.ftl](../examples/minimal/assets/localizations/en/numbers.ftl).

## Keep the number and grammar in sync

1. Choose the locale of the loaded catalog. Apply your rounding and visible
   precision rules once to an ICU4X `Decimal`.
2. Pass that decimal to [PluralRules](https://docs.rs/icu_plurals/latest/icu_plurals/struct.PluralRules.html)
   and [DecimalFormatter](https://docs.rs/icu_decimal/latest/icu_decimal/struct.DecimalFormatter.html).
   The example's `plural_key` helper converts the category to a CLDR keyword.
3. Pass the keyword and formatted text to `msg_remaining(plural, value)`.

```ftl
# $plural (String) - ICU plural category for the displayed number.
# $value (String) - Number formatted for the active locale.
remaining = { $plural ->
    [one] { $value } item left
   *[other] { $value } items left
    }
```

The message uses `$plural` first to choose a branch and `$value` second to
display the number. The generated method follows that order. Reordering
the type annotations leaves the signature unchanged.

## Reuse formatters

Keep the catalog, formatter and plural rules together for each locale
and set of formatting options. When the language changes, select the
matching services and recompute the text. Recompute it when the number
or the formatting options change, too.

The application owns the formatting dependencies. The generator uses
ICU4X on the build host for [locale inheritance](locale-inheritance.md).
You can use other formatters at runtime. Check your formatter's input
limits and plural operand limits before accepting arbitrary precision.

## Right-to-left text

Fluent can surround interpolated values with invisible isolation marks.
Preserve them when passing the message to your renderer. The renderer
handles bidirectional layout, shaping and fonts. Choosing Arabic digits
does not change the direction of the surrounding interface.
