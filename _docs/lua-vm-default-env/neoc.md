# What a neoc script starts with

You can compute with Luau’s base functions and libraries such as `math`, `string`, `utf8`, `table` and `buffer` immediately, and `newproxy` is there as in Lute ([journal](../require-uri/log/2026-12-06-require-by-path-and-lutes-library.md)). `print` writes to standard output. The VM provides `require` and `package` for loading modules. Host facilities come through those modules. For example, read a process environment variable with `require("std:env").var("NAME")` after granting `std:env`. The traditional `os`, `io` and `debug` globals are absent.

Try this without granting any modules:

```sh
neoc run --no-prompt -e 'print(type(math), type(os), type(io))'
# table   nil   nil
```

Arguments after `--` appear in `_NEOC_ARGS`, indexed from 1. With no arguments that global is nil, so use `local args = _NEOC_ARGS or {}` when you want to iterate over it. A CLI flag belongs before the separator.

[Journal: what the host supplies](log/2026-12-04-what-the-host-supplies.md) · [Script environment contract](../../crates/neoc/requirements/designs/006-built-in-module-catalogue.md#globals-a-script-does-not-have)
