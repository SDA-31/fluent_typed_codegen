# Translation rules and locale filters

Use `# @translate=no` to keep the original when a translation is missing.
Add a [locale filter](#choose-languages) to keep it only in selected languages.
A valid local translation always wins.

Write the rule in a [Fluent comment](https://projectfluent.org/fluent/guide/comments.html)
directly above the source message or term. `fluent_typed_codegen` interprets
these comments at build time.

- [Keep the original with `@translate=no`](#keep-the-original)
- [`@localeFilterType`](#localefiltertype) selects which locales follow `@translate`.
- [`@localeFilterList`](#localefilterlist) specifies which languages to match.
- [Match a locale range](#match-a-locale-range)
- [Handle warnings and errors](#handle-warnings-and-errors)
- [Format the original in another language](#format-the-original-in-another-language)
- [Background on Fluent comments](#background-on-fluent-comments)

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

Without a filter, `@translate=no` applies to every target locale. A missing
entry takes the source template directly, even when a parent has a translation.
With `@translate=yes` alone or no directives, the usual
[inheritance rules](locale-inheritance.md#trace-a-missing-translation) apply.

To protect just a name inside a sentence, put the rule on a term.

```ftl
# @translate=no
-brand = Orbit

welcome = Welcome to { -brand }!
```

Spanish can translate `welcome` as `¡Te damos la bienvenida a { -brand }!`
and omit `-brand`. Each referenced entry has its own rule.

## Choose languages

The filter selects where `@translate` applies. Other locales use the
opposite rule. If you omit `@translate`, the generator assumes `yes`.

- **`yes`** requires a translation. A locale can inherit one from a parent.
  If neither provides it, the build fails.
- **`no`** uses the original when the local entry is missing, even if a
  parent has a translation. A different local translation wins with a
  [warning](#handle-warnings-and-errors).

The rule changes the text returned by a typed method. The same method
remains available in every locale.

### `@localeFilterType`

`include` selects locales that match [`@localeFilterList`](#localefilterlist).
`exclude` selects all other locales. Distinct directives can appear in any order.

| `@translate` | `@localeFilterType` | Matches the list | Outside the list |
| --- | --- | --- | --- |
| `yes` (default) | `include` (default) | Translate or inherit | Keep the original |
| `yes` | `exclude` | Keep the original | Translate or inherit |
| `no` | `include` | Keep the original | Translate or inherit |
| `no` | `exclude` | Translate or inherit | Keep the original |

[W3C ITS 2.0 §8.10](https://www.w3.org/TR/its20/#LocaleFilter) defines the
filter names and [defaults to `include`](https://www.w3.org/TR/its20/#LocaleFilter-implementation).
[XLIFF 2.2 §4.8.6.3](https://docs.oasis-open.org/xliff/xliff-core/v2.2/xliff-extended-v2.2-part2.html#Locale_Filter)
uses `translate` to express the filter result once the target locale is known.
The [locale filter annotation](https://docs.oasis-open.org/xliff/xliff-core/v2.2/xliff-extended-v2.2-part2.html#localeFilterAnnotation)
also allows an optional `translate` attribute.

The table above defines how `fluent_typed_codegen` combines the directives.
In particular, the generator applies the opposite rule outside the filter.

### `@localeFilterList`

Use one language range (`es-MX`) or a comma-separated list (`|es,ja|`).
The commas separate ranges. The vertical bars quote the whole value,
following [Unicode MessageFormat literals](https://www.unicode.org/reports/tr35/tr35-messageFormat.html#Literals).

The generator requires a nonempty list when you set
[`@localeFilterType`](#localefiltertype). A range can cover several locales.
For example, `es` also [matches `es-MX`](#match-a-locale-range).

### Translate only in selected languages

```ftl
# @translate=yes
# @localeFilterType=include
# @localeFilterList=|es,ja|
title = The Long Way Home
```

Spanish and Japanese use ordinary translations. `es-MX` can inherit from
`es`. Other locales can omit `title` to keep the English title.
The list alone has the same effect because `yes` and `include` are the defaults.

### Keep the original in selected languages

The [regional menu](../examples/regional-menu/README.md#filter-the-product-name)
keeps the product name in English for Mexican Spanish.

```ftl
# @translate=no
# @localeFilterType=include
# @localeFilterList=es-MX
product = Orbit
```

Spanish defines `product = Órbita`. Mexican Spanish omits it. The same
`msg_product()` call returns `Órbita` in `es` and `Orbit` in `es-MX`.
The shorter form uses just `@translate=no` and `@localeFilterList=es-MX`.

To keep the original **everywhere except Spanish**, use `exclude` with
the broader range `es`. Both `es` and `es-MX` can then use the Spanish translation.

```ftl
# @translate=no
# @localeFilterType=exclude
# @localeFilterList=es
product = Orbit
```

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
- **Missing filter list.** Supply `@localeFilterList` whenever you set
  `@localeFilterType`, even with an explicit `@translate`.
- **Repeated directive.** The last value of each directive wins with a
  warning. Every value must be valid, including earlier ones.
- **A local translation overrides the original.** Keep an intentional override or
  remove it to restore the original. The warning points to the local definition
  and the source rule. Comparison ignores comments and attribute order but
  checks the text, references and selectors.

The generator removes processed directive lines from prepared files. It
preserves ordinary comments and source annotations such as `# $name (String)`.
After choosing a translation, it records each method argument in an
[`@arg` comment](cli.md#argument-types-in-exported-files). These comments
describe the finished file and have no effect on parent selection.
Use [`origins`](cli.md#find-the-source-of-a-message) to locate the rule
in the source file.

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

## Background on Fluent comments

The Fluent project has discussed [semantic comments](https://github.com/projectfluent/fluent/issues/16)
for tools that read FTL files. The proposals cover
[`@` tags for message metadata](https://github.com/projectfluent/fluent/issues/139)
and [descriptions of variables](https://github.com/projectfluent/fluent/issues/140).
The three directives in this guide are specific to `fluent_typed_codegen`.
