--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/regex")`.

--- How a pattern is read. Each flag can also be switched on inside the pattern: `(?i)`, `(?m)`, `(?s)`, `(?x)`.
export type Flags = {
	--- Letters match in either case. Default: `false`.
	case_insensitive: boolean?,
	--- `^` and `$` match at line breaks, not only at the ends of the text. Default: `false`.
	multi_line: boolean?,
	--- `.` matches a line break too. Default: `false`.
	dot_matches_newline: boolean?,
	--- White space in the pattern is ignored and `#` starts a comment (free-spacing patterns). Default: `false`.
	ignore_whitespace: boolean?,
}

--- One capture group of a match.
export type Group =
	--- The group took part in the match.
	{ kind: "matched", text: string, start: number, finish: number }
	--- An optional group that did not take part (`(a)?` against `b`). The list stays dense: a group is never
	--- missing from `groups`.
	| { kind: "unmatched" }

--- A match of a pattern in a text.
export type Match = {
	--- The whole match.
	text: string,
	--- The first byte of the match, counting from 1, as `string.find` counts. Byte offsets, not characters.
	start: number,
	--- The last byte of the match (inclusive); `start - 1` for an empty match.
	finish: number,
	--- The capture groups in order, group 0 (the whole match) left out.
	groups: { Group },
	--- The named groups that took part, by name.
	named: { [string]: string },
}

--- A compiled pattern, reusable. `tostring` gives its source.
export type Pattern = {
	--- The pattern as it was written. Read-only.
	source: string,
	--- `true` when `text` contains at least one match.
	is_match: (self: Pattern, text: string) -> boolean,
	--- The first match in `text`, or `nil` when there is none.
	find: (self: Pattern, text: string) -> Match?,
	--- Every non-overlapping match in `text`, in order; empty when nothing matches.
	find_all: (self: Pattern, text: string) -> { Match },
	--- Replace the first match in `text`. The replacement reads `$0`, `$1` and `${name}` as groups (`$$` is a
	--- dollar sign).
	replace: (self: Pattern, text: string, replacement: string) -> string,
	--- Replace every match; the replacement reads groups as in `replace`.
	replace_all: (self: Pattern, text: string, replacement: string) -> string,
	--- Split `text` on every match. `limit` caps the number of parts (the last holds the rest); `0` or `nil`
	--- is no cap. A match at either end leaves an empty part there.
	split: (self: Pattern, text: string, limit: number?) -> { string },
}

--- The statics of `Pattern`.
export type PatternStatics = {
	--- Compile `pattern`.
	---
	--- ```luau
	--- local p = assert(regex.Pattern.new("hello", { case_insensitive = true }))
	--- assert(p:is_match("Hello, world!"))
	--- local _, err = regex.Pattern.new("(abc")
	--- assert(err ~= nil and err.kind == "syntax")
	--- ```
	new: (pattern: string, flags: Flags?) -> (Pattern?, RegexError?),
}

--- The kinds of `RegexError`.
export type RegexErrorKind = "syntax" | "too_big"

--- Why a pattern could not be compiled.
export type RegexError =
	--- The pattern is not valid regex syntax (an unclosed group, an unsupported lookaround, ...).
	{ kind: "syntax", reason: string, message: string, op: string }
	--- The compiled pattern would be larger than the compiler's size limit.
	| { kind: "too_big", limit: number, message: string, op: string }

local regex: {
	Pattern: PatternStatics,
	--- Compile `pattern` and test `text` in one call.
	---
	--- ```luau
	--- assert(assert(regex.is_match("\\d+", "abc 123")))
	--- ```
	is_match: (pattern: string, text: string, flags: Flags?) -> (boolean?, RegexError?),
	--- Compile `pattern` and find its first match in `text`: the match, `nil` when there is none, or the error.
	---
	--- ```luau
	--- local m = assert(regex.find("(\\d+)-(\\d+)", "size 12-34 px"))
	--- assert(m.text == "12-34" and m.start == 6 and m.finish == 10)
	--- assert(m.groups[1].kind == "matched" and m.groups[1].text == "12")
	--- ```
	find: (pattern: string, text: string, flags: Flags?) -> (Match?, RegexError?),
	--- Compile `pattern` and find every match in `text`.
	find_all: (pattern: string, text: string, flags: Flags?) -> ({ Match }?, RegexError?),
	--- Replace the first match. The replacement reads `$0`, `$1` and `${name}` as groups.
	replace: (pattern: string, text: string, replacement: string, flags: Flags?) -> (string?, RegexError?),
	--- Replace every match; the replacement reads groups as in `replace`.
	---
	--- ```luau
	--- assert(assert(regex.replace_all("(\\w+)=(\\w+)", "a=1 b=2", "$2=$1")) == "1=a 2=b")
	--- ```
	replace_all: (pattern: string, text: string, replacement: string, flags: Flags?) -> (string?, RegexError?),
	--- Split `text` on every match of `pattern`; `limit` caps the number of parts (`0` or `nil` is no cap).
	split: (pattern: string, text: string, limit: number?, flags: Flags?) -> ({ string }?, RegexError?),
	--- Escape every regex metacharacter in `text`, so the result matches `text` literally.
	escape: (text: string) -> string,
} = nil :: any

return regex
