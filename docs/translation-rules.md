# Translation rules and locale filters

When a translation is missing, `# @translate=no` keeps the original.
A [locale filter](#choose-languages) applies that rule to selected languages.
A valid local translation always wins.

Write the rule in a [Fluent comment](https://projectfluent.org/fluent/guide/comments.html)
directly above the source message or term. `fluent_typed_codegen` interprets
these comments at build time.

- [Keep the original with `@translate=no`](#keep-the-original)
- [`@localeFilterType`](#localefiltertype) chooses whether to include or exclude languages.
- [`@localeFilterList`](#localefilterlist) specifies which languages to match.
- [Match a locale range](#match-a-locale-range)
- [Handle warnings and errors](#handle-warnings-and-errors)
- [Format the original in another language](#format-the-original-in-another-language)

## Keep the original

To keep a product name across languages, put `# @translate=no` directly
above the message in the **source-language FTL file**. Translators can
then omit that message.

```ftl
# @translate=no
product = Orbit
```

The `yes` and `no` values follow [W3C ITS 2.0 §8.2, Translate](https://www.w3.org/TR/its20/#trans-datacat).
[Unicode MessageFormat](https://www.unicode.org/reports/tr35/tr35-messageFormat.html#Attributes)
uses `@translate=no` in an example. The generator applies the rule to the
whole entry, including Fluent attributes such as `.tooltip`.

Suppose English defines the product name and Mexican Spanish inherits
from Spanish. Here is what each language displays.

| Target | Local entry | Displayed text | Diagnostic |
| --- | --- | --- | --- |
| `es` | `product = Órbita` | Órbita | Warning about the explicit translation |
| `es-MX` | Omitted | Orbit | None for this entry |
| `ja` | `product = Orbit` | Orbit | None |

If an excluded locale omits the entry, it takes the source template
directly, even when a parent has a translation. With `@translate=yes` or
no directive, the usual [inheritance rules](locale-inheritance.md#trace-a-missing-translation) apply.

To protect just a name inside a sentence, put the rule on a term.

```ftl
# @translate=no
-brand = Orbit

welcome = Welcome to { -brand }!
```

Spanish can translate `welcome` as `¡Te damos la bienvenida a { -brand }!`
and omit `-brand`. Each referenced entry has its own rule.

## Choose languages

[W3C ITS 2.0 §8.10, Locale Filter](https://www.w3.org/TR/its20/#LocaleFilter)
defines `localeFilterList` and `localeFilterType` to select where content
applies. The generator uses that selection to decide whether a missing
entry follows normal inheritance or takes the source text directly.

**Omit `@translate` when using a filter.** Adding `@translate=yes` or
`@translate=no` to the same source entry causes a build error in either
order. This restriction belongs to the generator.
[XLIFF 2.2 §4.8.6.3.3](https://docs.oasis-open.org/xliff/xliff-core/v2.2/xliff-extended-v2.2-part2.html#localeFilterAnnotation)
allows `translate` on a locale filter annotation.

### `@localeFilterType`

Choose how to interpret [`@localeFilterList`](#localefilterlist).
A list alone defaults to `include`, as in
[ITS 2.0 §8.10.2](https://www.w3.org/TR/its20/#LocaleFilter-implementation).

| Type | Matching locales | Other locales |
| --- | --- | --- |
| [`include`](#translate-only-in-selected-languages) | Translate or inherit | Keep the original |
| [`exclude`](#keep-the-original-in-selected-languages) | Keep the original | Translate or inherit |

These rules apply when the local entry is missing. A valid local override
still wins. A different translation in an excluded locale produces a
[warning](#handle-warnings-and-errors).

### `@localeFilterList`

Use one language range (`es-MX`) or a comma-separated list (`|es,ja|`).
The commas separate ranges. The vertical bars quote the whole value,
following [Unicode MessageFormat literals](https://www.unicode.org/reports/tr35/tr35-messageFormat.html#Literals).

The generator requires a nonempty list when you set
[`@localeFilterType`](#localefiltertype). A range can cover several locales.
For example, `es` also [matches `es-MX`](#match-a-locale-range).

### Translate only in selected languages

```ftl
# @localeFilterType=include
# @localeFilterList=|es,ja|
title = The Long Way Home
```

Spanish and Japanese use ordinary translations. `es-MX` can inherit from
`es`. Other locales can omit `title` to keep the English title.
`include` is the default, so you can omit the `@localeFilterType` line.

### Keep the original in selected languages

```ftl
# @localeFilterType=exclude
# @localeFilterList=es-MX
title = The Long Way Home
```

If `es` translates the title and `es-MX` omits it, `es-MX` displays
`The Long Way Home`. Other locales use ordinary translations.

## Match a locale range

The generator matches each range against the **target tag** using
[RFC 4647 extended filtering](https://www.rfc-editor.org/rfc/rfc4647.html#section-3.3.2).

| Range | Matches | Example outside the range |
| --- | --- | --- |
| `es` | `es`, `es-MX` | `pt` |
| `es-419` | `es-419` | `es-MX`, even if its parent is `es-419` |
| `*-CA` | `en-CA`, `fr-CA` | `fr-FR` |

## Handle warnings and errors

- **Rule has no effect.** Check the spelling and case. Use one directive per
  line in the attached `#` block of the source message or term. Group
  comments (`##`), resource comments (`###`) and target translations do
  not set rules. A blank line detaches the comment and causes an error.
- **Conflicting rules.** Choose either `@translate=yes` or `@translate=no`,
  or use a filter. A filter type requires a list. Repeating a directive
  warns and uses the last value. Every value must be valid.
- **An excluded translation differs.** Keep an intentional override or
  remove it to restore the original. The warning points to the local definition
  and the source rule. Comparison ignores comments and attribute order but
  checks the text, references and selectors.

The generator removes processed directive lines from prepared files. It
preserves ordinary comments and argument annotations. Edit the source files.
Use [`origins`](cli.md#find-the-source-of-a-message) to locate a rule.

## Format the original in another language

`@translate=no` keeps the template. Fluent still formats it in the target
locale. A protected English `Welcome to { -brand }!` with a local Spanish
`-brand = Órbita` displays `Welcome to Órbita!`. Selectors also use the
target locale.

```ftl
# $n (Number) - Item count
# @translate=no
count = { $n ->
    [one] { $n } item
   *[other] { $n } items
}
```

Russian selects `one` for 21, so the English template produces `21 item`
(isolation marks omitted). Translate the sentence when its grammar matters.
References and selectors alone do not trigger a translation warning.
`fluent-typed` can warn about the copied `$n` annotation in the prepared
Russian file. Keep the type annotation in the source.
