--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/ini")`.

--- The kinds of `ParseError`.
export type ParseErrorKind = "control_byte" | "unclosed_section" | "empty_section_name" | "syntax"

--- Why a text is not an INI document.
export type ParseError =
	--- The text holds a control byte (0 to 8), which no INI file has.
	{ kind: "control_byte", offset: number, byte: number, message: string, op: string }
	--- A `[` that starts a line has no `]`.
	| { kind: "unclosed_section", line: number, message: string, op: string }
	--- A section header is `[]`.
	| { kind: "empty_section_name", line: number, message: string, op: string }
	--- Anything else the parser refuses.
	| { kind: "syntax", line: number, column: number, reason: string, message: string, op: string }

--- How `parse` reads a dialect.
export type ParseOptions = {
	--- A line that starts with one of these is a comment. There are no inline comments. Default: `[";","#"]`.
	comment_symbols: { string }?,
	--- The first of these on a line splits the key from the value. Default: `["="]`.
	delimiters: { string }?,
	--- Lower-case every section and key name. Default: `false`.
	lowercase_keys: boolean?,
}

--- What `stringify` writes for a key: `true` is a bare key, anything else is `key=value`.
export type Scalar = boolean | string | number

--- How `stringify` writes.
export type StringifyOptions = {
	--- Write `key = value` instead of `key=value`. Default: `false`.
	spacing: boolean?,
}

--- What a key holds once parsed: its text, or `true` for a bare key (a line with no delimiter).
export type Value = boolean | string

local ini: {
	--- Parse INI text into sections of keys. Keys before the first section are under the `""` section; a bare key
	--- (no delimiter) is `true`; a repeated key keeps its last value and a repeated section is merged.
	---
	--- ```luau
	--- local doc = assert(ini.parse("name=demo\n[server]\nhost=localhost\nverbose"))
	--- assert(doc[""].name == "demo" and doc.server.host == "localhost" and doc.server.verbose == true)
	--- local _, err = ini.parse("[server")
	--- assert(err ~= nil and err.kind == "unclosed_section" and err.line == 1)
	--- ```
	parse: (text: string, opts: ParseOptions?) -> ({ [string]: { [string]: Value } }?, ParseError?),
	--- Write sections of keys as INI text: the `""` section first, without a header, then the others in sorted
	--- order with a blank line between them.
	---
	--- ```luau
	--- local text = ini.stringify({ [""] = { name = "demo" }, server = { port = 8080, verbose = true } })
	--- assert(text == "name=demo\n\n[server]\nport=8080\nverbose\n")
	--- assert(ini.stringify({ s = { k = "v" } }, { spacing = true }) == "[s]\nk = v\n")
	--- ```
	stringify: (config: { [string]: { [string]: Scalar } }, opts: StringifyOptions?) -> string,
} = nil :: any

return ini
