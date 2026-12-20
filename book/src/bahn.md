# Bahn
`Mond` is the language and `bahn` is the CLI / build tool. `Bahn` aims to work just like `Cargo` does for `Rust`. To get started, simply run:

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

Run `bahn add` from the directory containing `bahn.toml`.

To add a Git dependency, pass the repository's SSH address followed by a tag.
This example adds `http` at tag `0.0.3`.

```shell
bahn add git git@github.com:benjaminjellis/http.git 0.0.3
```

To add a local package, pass the path to its directory. Relative paths start
at the project directory.

```shell
bahn add path ../jupiter
```

Bahn takes the dependency name from the repository name (without `.git`) or
the local directory name. These commands add the following entries to `bahn.toml`.

```toml
[dependencies]
http = { git = "git@github.com:benjaminjellis/http.git", tag = "0.0.3" }
jupiter = { path = "../jupiter" }
```

The name must match the package's declared name. Use it in imports such as
`(use http/request)`. If the name already exists, Bahn leaves the manifest
unchanged. Edit the existing entry in `bahn.toml` to update it.

`bahn add` edits `bahn.toml`, preserving comments and other settings. It does not
fetch or validate remote packages. The next `bahn build`, `bahn run`, or `bahn test`
resolves dependencies and refreshes `bahn.lock` when needed.
