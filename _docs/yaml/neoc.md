# YAML in neoc

`require("@neoc/yaml")` reads a YAML document into a plain table and writes a table as YAML. It is built into neoc, so there is nothing to install. Grant it like any built-in: `neoc run --allow @neoc/yaml main.luau`, or `NEOC_ALLOW=@neoc/yaml`. Without the grant the run stops with `permission denied for module "@neoc/yaml"`. The module opens no file, network or process, so the grant is only a statement that the script handles YAML.

```luau
local yaml = require("@neoc/yaml")

local text = assert(yaml.encode({ name = "svc", description = "Key: value # not a comment", tags = { "a", "b" } }))
print(text)
-- description: "Key: value # not a comment"
-- name: svc
-- tags:
-- - a
-- - b

local config = assert(yaml.decode_string(text)) :: { name: string, description: string, tags: { string } }
print(config.description) -- Key: value # not a comment
```

- **Four functions.** `decode_string(text)` and `encode(value)` do the work; `decode(reader)` and `encode_to(value, writer)` do it through anything with a `read_all` or `write` method, such as `@neoc/io`'s readers and writers. They are the four functions of the former `vnd:serde_yaml` module, with the same results, so only the name you require changes.
- **Errors are returned.** `local doc, err = yaml.decode_string(text)`: `err.kind` is `syntax` (with `line`, `column` and `reason`) or `invalid` (several documents). `encode` returns `nil, err` for `unsupported`. A value that is not plain data (a function, a buffer) is refused as an argument and raises; a table that contains itself, or is too deep or too large, is `unsupported`.
- **What comes back is plain data.** A YAML `null` is `nil`, so a null value is a missing key; an alias is a copy; a timestamp is its text; a number or boolean key is its text. A tagged value, a key that is a sequence or a mapping, and a second document are refused. Keys are written sorted.
- **Strings survive.** Text that YAML would read as something else (`null`, `yes`, `1.5`, `a: b`, ` #`, a leading `-`, a line break) is quoted when written and comes back byte for byte.
- **Limits.** Text over 8 MiB is refused before it is parsed (`kind` `invalid`). The parser stops at 200,000 nodes, 8 MiB of scalar text or 128 levels of nesting, with aliases counted by what they expand to, so a small document cannot stand for a huge table (`kind` `syntax`, the reason names the budget). `encode` and `encode_to` refuse a value past the same node and byte limits, nested past 128 levels, or that contains itself (`unsupported`), found in one walk of the table that counts each node and byte before copying it (a list counts its `nil` slots, a vector its three components), and write nothing. A document exactly at a limit reads. The parser is [serde-saphyr](https://crates.io/crates/serde-saphyr), safe Rust and maintained (`serde_yaml` is not); nothing in it reads another file. Comments and formatting do not survive a decode and encode, and a text that needs quoting is written double-quoted.
- **Types.** The editor sees [`types/neoc/yaml.luau`](../../tooling/neoc-types/types/neoc/yaml.luau); `decode_string` gives `unknown`, which a script casts to the shape of its own file.

Journal: [YAML is a built-in module](log/2026-12-08-yaml-is-a-built-in-module.md) · [Story 039](../../crates/neoc/requirements/stories/039-read-and-write-yaml.md) · [Script permissions](../permissions/neoc.md)
