# Bahn
`Mond` is the language and `bahn` is the CLI / build tool. `Bahn` seeks to behave just like `Cargo` does for `Rust`. To get started, simply run:

```shell
bahn new hello_world
```

This will create a new directory `hello_world`. You can then run:

```shell
cd hello_world
bahn run
```

And you should see "hello world" printed to stdout.

If you look in `src/main.mond`, you'll see this:

```
(use std/io)

(let main {}
  (io/println "hello world"))
```

## Adding dependencies

Add a Git dependency with an explicit tag, branch, or revision:

```shell
bahn add http --git https://github.com/benjaminjellis/http.git --tag 0.0.3
bahn add http --git https://github.com/benjaminjellis/http.git --branch main --replace
```

For a local package:

```shell
bahn add jupiter --path ../jupiter
```

The dependency name must match the package's declared name and is used in imports
(for example, `(use http/request)`). Paths are relative to the project directory.
Git dependencies require exactly one of `--tag`, `--branch`, or `--rev`.
Use `--replace` to change an existing dependency; otherwise Bahn leaves it unchanged
and reports an error.

`bahn add` edits `bahn.toml`, preserving comments and other settings. It does not
fetch or validate remote packages. The next `bahn build`, `bahn run`, or `bahn test`
resolves dependencies and refreshes `bahn.lock` when needed.
