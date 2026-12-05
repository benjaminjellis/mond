# Pipe
Use `|>` to pass a value through a sequence of functions.

```mond
(let add_two {x y} (+ x y))

(let main {}
  (let [x (|> 10
              (add_two 1)
              (add_two 1)
              (add_two 1)
              (add_two 1)
              (add_two 1))]
    (debug x)))
```

Running this will print
```
15
```

## Placeholder Pipe

By default, each pipe step receives the current value as its single argument:

```mond
(|> x first_step next_step)
```

This is equivalent to:

```mond
(next_step (first_step x))
```

If you need to place the piped value somewhere else in a step, use `_` as a
placeholder:

```mond
(|> 3
    (+ 1 _)
    (* _ 2))
```

This is equivalent to:

```mond
(* (+ 1 3) 2)
```

Rules:

- If a step has no `_`, `|>` keeps normal behavior and passes the value as a
  single argument.
- If a step has exactly one `_`, the piped value is inserted at `_`.
- If a step has more than one `_`, compilation fails.
