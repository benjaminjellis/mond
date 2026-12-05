# Language tour
Source files use the extension `.mond` and `Mond` source is written as [s-expressions](https://en.wikipedia.org/wiki/S-expression). This next section is intended to give you a high-level overview of syntax.

Note: `Mond` is still in the early stages of development and syntax is likely to change.

## Expressions compose

Runtime expressions produce values and can be nested wherever a value of the
appropriate type is expected. `if` and `match` return the selected branch's value;
the branches must have compatible types. A local `let` returns its body's value.
Even the function being called can be an expression:

```mond
(let main {}
  (debug ((if True
            (f {x} -> (+ x 1))
            (f {x} -> x))
          41)))
```

Use `do` to evaluate several expressions in order and return the last value:

```mond
(let main {}
  (debug (+ 1 (do (debug "calculating") 41))))
```

Function and local-binding bodies also support this sequencing. Bindings stay
inside their scope, and an inner binding shadows an outer name. Effects such as
`debug` return `Unit`, written `()`, and can be sequenced like other expressions.

Calls evaluate the callee first, then apply arguments from left to right. Each
step of a curried application happens before the next argument is evaluated.
Only the selected branch of an `if` or `match` runs; `and` and `or` short-circuit.

Types, imports, extern declarations, and named function declarations belong at
module level. To bind a function locally, use a lambda:

```mond
(let main {}
  (let [increment (f {x} -> (+ x 1))]
    (debug (increment 41))))
```
