# Lists

Square brackets construct immutable lists. Every element has the same type.

```mond
(let numbers {} [1 2 3])
(let prepend {head tail} [head | tail])
```

`[]` is empty. `[a b | rest]` adds `a` and `b` before the elements of
`rest`, which must be a list of the same element type.

The same shapes work in patterns. `[a b]` matches exactly two elements, and
`[a b | rest]` matches at least two elements and binds the remaining list.

```mond
(let copy {items}
  (match items with
    [] -> []
    [head | tail] -> [head | (copy tail)]))
```

In `(match [x y] with ...)`, the target is one list. In
`(match x y with ...)`, the match has two targets.
