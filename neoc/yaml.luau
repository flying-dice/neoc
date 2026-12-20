--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-types --lib
-- The types of `require("@neoc/yaml")`.

--- The kinds of `DecodeError`.
export type DecodeErrorKind = "syntax" | "invalid"

--- Why a text is not a YAML document this module reads.
export type DecodeError =
	--- The text breaks YAML's grammar at a place, or holds there what plain data cannot (a tagged value, a key
	--- that is a sequence or a mapping, an alias with no anchor, nesting past the parser's limit).
	{ kind: "syntax", line: number, column: number, reason: string, message: string, op: string }
	--- The text as a whole is refused: it holds more than one document, say.
	| { kind: "invalid", reason: string, message: string, op: string }

--- The kinds of `EncodeError`.
export type EncodeErrorKind = "unsupported"

--- Why a value cannot be written as YAML.
export type EncodeError =
	--- The value holds something YAML has no form for.
	{ kind: "unsupported", reason: string, message: string, op: string }

--- The kinds of `ReadError`.
export type ReadErrorKind = "io" | "syntax" | "invalid"

--- Why a reader does not give a YAML document this module reads.
export type ReadError =
	--- The reader failed.
	{ kind: "io", reason: string, message: string, op: string }
	--- The text breaks YAML's grammar at a place, or holds there what plain data cannot (a tagged value, a key
	--- that is a sequence or a mapping, an alias with no anchor, nesting past the parser's limit).
	| { kind: "syntax", line: number, column: number, reason: string, message: string, op: string }
	--- The text as a whole is refused: it holds more than one document, say.
	| { kind: "invalid", reason: string, message: string, op: string }

--- The kinds of `WriteError`.
export type WriteErrorKind = "io" | "unsupported"

--- Why a value was not written to a writer as YAML.
export type WriteError =
	--- The writer failed.
	{ kind: "io", reason: string, message: string, op: string }
	--- The value holds something YAML has no form for.
	| { kind: "unsupported", reason: string, message: string, op: string }

local yaml: {
	--- Read `reader` to its end and parse what it gave as a YAML document, as `decode_string` does. A reader is any
	--- value with a `read_all` method, as `@neoc/io` readers have.
	---
	--- ```luau
	--- local reader = { read_all = function() return "name: alice\n" end }
	--- local doc = assert(yaml.decode(reader)) :: { name: string }
	--- assert(doc.name == "alice")
	--- ```
	decode: (reader: any) -> (unknown, ReadError?),
	--- Parse a YAML document as plain data: whatever the text holds. An empty text and `null` are `nil` (with no
	--- error).
	---
	--- ```luau
	--- local doc = assert(yaml.decode_string("name: alice\ntags: [a, b]\n"))
	--- local config = doc :: { name: string, tags: { string } } -- this script's own knowledge of its file
	--- assert(config.name == "alice" and config.tags[2] == "b")
	--- local _, err = yaml.decode_string("key: [unclosed")
	--- assert(err ~= nil and err.kind == "syntax" and err.line == 2)
	--- ```
	decode_string: (text: string | buffer) -> (unknown, DecodeError?),
	--- Write plain data as a YAML document: a table without holes is a sequence, any other table a mapping, `nil`
	--- is `null`. A number that is not finite is written `null`.
	---
	--- ```luau
	--- assert(yaml.encode({ name = "bob", tags = { "a", "b" } }) == "name: bob\ntags:\n- a\n- b\n")
	--- ```
	encode: (value: any) -> (string?, EncodeError?),
	--- Write plain data to `writer` as a YAML document, as `encode` writes it. Nothing is written when the value
	--- cannot be encoded. A writer is any value with a `write` method, as `@neoc/io` writers have.
	---
	--- ```luau
	--- local written = ""
	--- local writer = { write = function(_, text) written ..= text end }
	--- assert(yaml.encode_to({ name = "bob" }, writer))
	--- assert(written == "name: bob\n")
	--- ```
	encode_to: (value: any, writer: any) -> (boolean?, WriteError?),
} = nil :: any

return yaml
