# Match

You can pattern match with the keyword `match`. Write `with` after the targets. Use `->` to separate each pattern from its result. `_` is a wildcard.

Pattern matching works on single variables

```mond
(let describe {n}
  (match n with
    0 -> "zero"
    1 -> "one"
    _ -> "many"))
```


... on multiple variables

```mond
(let two_values {x y}
  (match x y with
    10 12 -> "matched"
    _ _ -> "not matched"))
```

or on lists with the cons operator

```mond
(let iterate {list}
  (match list with
    [] -> (debug "empty")
    [h | t] -> (do (debug h)
                   (iterate t))))

```

List patterns also support fixed-length and mixed forms.

```mond
(let describe {list}
  (match list with
    [x]          -> "singleton"
    [a b | rest] -> "at least two"
    []           -> "empty"))
```

`[x]` is equivalent to `[x | []]`, and `[a b | rest]` is equivalent to `[a | [b | rest]]`.


Use `(| pattern pattern ...)` for alternatives in any pattern position. Bind names outside the alternatives.

```mond
(let is_weekend {day}
  (match day with
    (| "Saturday" "Sunday") -> True
    _                     -> False))
```

Match arms can also use a guard with `if`:

```mond
(use std/option [Option])

(let classify_positive {value}
  (match value with
    (Some x) if (> x 0) -> "positive"
    (Some _)            -> "non-positive"
    None                -> "missing"))
```

You can also destructure records in `match` arms using named fields:

```mond
(type Person
  [:name String
   :age Int])

(let age_of {person}
  (match person with
    (Person :age age) -> age))
```

Record patterns can be partial (you do not need to list every field), and they can be nested:

```mond
(type Address
  [:city String])

(type Person
  [:name String
   :address Address])

(let city_of {person}
  (match person with
    (Person :address (Address :city city)) -> city))
```


Each match arm takes one result expression. Wrap multiple expressions in
`(do expr1 expr2 ...)` to evaluate them in order and return the last result.

Constructor patterns can ignore trailing fields with `..`:

```mond
(match interface with
  (IpV6 ..) -> "IPv6"
  (IpV4 first ..) -> (int_to_string first))
```

`..` must appear last and ignore at least one field. It binds no names.
Explicit patterns before it match fields from left to right. `_` still matches
exactly one field, and patterns without `..` must provide every field.
Redundant markers such as `(None ..)` or `(Some x ..)` are errors when `None`
has no fields and `Some` has one. Rest markers apply only to positional
constructor patterns; named-field record patterns already allow omitted fields.
