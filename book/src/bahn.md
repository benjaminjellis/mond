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
