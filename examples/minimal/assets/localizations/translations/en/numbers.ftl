# $plural (String) - ICU plural category for the displayed number.
# $value (String) - Number formatted for the active locale.
remaining = { $plural ->
    [one] { $value } item left
   *[other] { $value } items left
    }
# $count (Number) - Native Fluent numeric selector, independent of the Decimal adapter.
native = { $count ->
    [0] Empty
    [one] One item
   *[other] Several items
    }
