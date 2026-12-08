--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/text")`.

--- Where `truncate` may cut.
--- - `char`: Anywhere: as many characters as fit.
--- - `word`: Between words: the last whole word that fits.
export type Boundary = "char" | "word"

--- How `closest` lists its matches.
export type ClosestOptions = {
	--- The most matches to return; all of them when not given.
	limit: number?,
}

--- One character that is one display column wide: what the pad functions fill with.
export type Fill = string

--- A candidate and how far it is from the input.
export type Match = {
	--- The candidate, as given.
	match: string,
	--- Its Levenshtein distance from the input, in characters.
	distance: number,
}

--- The kinds of `TextError`.
export type TextErrorKind = "zero_width" | "too_large"

--- Why a text function refused its arguments.
export type TextError =
	--- A width of 0 leaves no room for any text.
	{ kind: "zero_width", message: string, op: string }
	--- The width is more than one call may build.
	| { kind: "too_large", requested: number, max: number, message: string, op: string }

--- How `truncate` cuts.
export type TruncateOptions = {
	--- Where the text may be cut. Default: `"char"`.
	boundary: Boundary?,
}

--- How `word_wrap` breaks lines.
export type WrapOptions = {
	--- Cut a word that is wider than the line into pieces (otherwise it overflows its line). Default: `false`.
	break_words: boolean?,
	--- Keep the line breaks of the text (otherwise they are spaces, and the text is one paragraph). Default: `true`.
	preserve_newlines: boolean?,
}

local text: {
	--- Convert to `camelCase`. Acronym boundaries are detected by the backing `heck` crate.
	---
	--- ```luau
	--- assert(text.to_camel_case("hello_world") == "helloWorld")
	--- ```
	to_camel_case: (text: string) -> string,
	--- Convert to `snake_case`.
	---
	--- ```luau
	--- assert(text.to_snake_case("HTTPSConnection") == "https_connection")
	--- ```
	to_snake_case: (text: string) -> string,
	--- Convert to `kebab-case`.
	to_kebab_case: (text: string) -> string,
	--- Convert to `PascalCase`.
	to_pascal_case: (text: string) -> string,
	--- Convert to `Title Case`.
	to_title_case: (text: string) -> string,
	--- Convert to `CONSTANT_CASE`.
	to_constant_case: (text: string) -> string,
	--- Greedy word wrap, display-width aware: `text` as lines of at most `width` columns. Wide characters count as
	--- 2, combining marks as 0.
	---
	--- ```luau
	--- assert(assert(text.word_wrap("hello world", 5)) == "hello\nworld")
	--- ```
	word_wrap: (text: string, width: number, opts: WrapOptions?) -> (string?, TextError?),
	--- Codepoint-based Levenshtein edit distance.
	---
	--- ```luau
	--- assert(text.levenshtein("kitten", "sitting") == 3)
	--- ```
	levenshtein: (a: string, b: string) -> number,
	--- Score each candidate against `input` by Levenshtein distance: the matches sorted nearest first, ties
	--- broken alphabetically. No candidates, no matches.
	---
	--- ```luau
	--- local best = text.closest("teh", { "the", "tea", "ten" }, { limit = 1 })
	--- assert(best[1].match == "tea" and best[1].distance == 1)
	--- ```
	closest: (input: string, candidates: { string }, opts: ClosestOptions?) -> { Match },
	--- Truncate `text` so its display width is at most `max_len`. The `...` ellipsis counts toward the limit; when
	--- `max_len` cannot hold it, the text is cut with no ellipsis.
	---
	--- ```luau
	--- assert(text.truncate("hello world", 8) == "hello...")
	--- ```
	truncate: (text: string, max_len: number, opts: TruncateOptions?) -> string,
	--- Pad `text` on the left so its display width is `width` (default fill is a space).
	---
	--- ```luau
	--- assert(assert(text.pad_left("42", 5, "0")) == "00042")
	--- ```
	pad_left: (text: string, width: number, fill: Fill?) -> (string?, TextError?),
	--- Pad `text` on the right so its display width is `width` (default fill is a space).
	pad_right: (text: string, width: number, fill: Fill?) -> (string?, TextError?),
	--- Pad `text` on both sides so its display width is `width`. An uneven padding puts the extra column on the
	--- right.
	center: (text: string, width: number, fill: Fill?) -> (string?, TextError?),
	--- Convert `text` to a URL-safe ASCII slug: transliterate with `deunicode`, lowercase, join words with hyphens.
	---
	--- ```luau
	--- assert(text.slugify("Café résumé") == "cafe-resume")
	--- ```
	slugify: (text: string) -> string,
	--- Remove Unicode white space (spaces, tabs, line breaks, U+00A0, U+3000, ...) from both ends of `text`. Text
	--- that is not valid UTF-8 is refused as an argument (repair it with `to_valid_utf8` first).
	trim: (text: string) -> string,
	--- Remove Unicode white space from the start of `text`.
	trim_start: (text: string) -> string,
	--- Remove Unicode white space from the end of `text`.
	trim_end: (text: string) -> string,
	--- Clip `text` to at most `max` characters. A character is an extended grapheme cluster (UAX #29, what
	--- `@neoc/unicode.graphemes` yields): a flag emoji or a letter with its combining accent is one, and is never cut
	--- apart. When `text` is cut and `ellipsis` is given, the ellipsis ends the result and counts toward `max`; an
	--- ellipsis longer than `max` is left out.
	---
	--- ```luau
	--- assert(text.clip("hello world", 8, "...") == "hello...")
	--- ```
	clip: (text: string, max: number, ellipsis: string?) -> string,
	--- Make any byte string valid UTF-8: bytes that are not part of a character become U+FFFD. Valid input is
	--- returned as it is.
	---
	--- ```luau
	--- assert(text.to_valid_utf8("a\255b") == "a\u{FFFD}b")
	--- ```
	to_valid_utf8: (bytes: string | buffer) -> string,
	--- Remove what a terminal would act on instead of show: escape sequences (colours, cursor movement, window
	--- titles) and control characters. Line feeds and tabs stay, so `\r\n` becomes `\n`. Each line is read on its
	--- own, so a sequence that is never ended takes the rest of its line and no more.
	---
	--- ```luau
	--- assert(text.strip_ansi("\27[31mred\27[0m") == "red")
	--- ```
	strip_ansi: (text: string) -> string,
} = nil :: any

return text
