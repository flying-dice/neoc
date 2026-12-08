--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/unicode")`.

--- The `General_Category` of a codepoint (UAX #44), by its two-letter abbreviation.
--- - `Lu`: Uppercase letter.
--- - `Ll`: Lowercase letter.
--- - `Lt`: Titlecase letter.
--- - `Lm`: Modifier letter.
--- - `Lo`: Other letter.
--- - `Mn`: Nonspacing mark.
--- - `Mc`: Spacing mark.
--- - `Me`: Enclosing mark.
--- - `Nd`: Decimal digit.
--- - `Nl`: Letter number (Roman numerals).
--- - `No`: Other number.
--- - `Pc`: Connector punctuation.
--- - `Pd`: Dash punctuation.
--- - `Ps`: Opening punctuation.
--- - `Pe`: Closing punctuation.
--- - `Pi`: Initial quote.
--- - `Pf`: Final quote.
--- - `Po`: Other punctuation.
--- - `Sm`: Math symbol.
--- - `Sc`: Currency symbol.
--- - `Sk`: Modifier symbol.
--- - `So`: Other symbol.
--- - `Zs`: Space separator.
--- - `Zl`: Line separator.
--- - `Zp`: Paragraph separator.
--- - `Cc`: Control character.
--- - `Cf`: Format character.
--- - `Cs`: Surrogate.
--- - `Co`: Private use.
--- - `Cn`: Not assigned.
export type Category = "Lu" | "Ll" | "Lt" | "Lm" | "Lo" | "Mn" | "Mc" | "Me" | "Nd" | "Nl" | "No" | "Pc" | "Pd" | "Ps" | "Pe" | "Pi" | "Pf" | "Po" | "Sm" | "Sc" | "Sk" | "So" | "Zs" | "Zl" | "Zp" | "Cc" | "Cf" | "Cs" | "Co" | "Cn"

--- Exactly one codepoint (not one grapheme: `é` written as `e` and a combining accent is two).
export type Codepoint = string

--- A Unicode normalisation form.
--- - `nfc`: Canonical composition: combining sequences are composed (`e` + U+0301 becomes `é`).
--- - `nfd`: Canonical decomposition: composed characters are split into base and combining marks.
--- - `nfkc`: Compatibility composition: like `nfc`, and compatibility characters are folded too (`ﬁ` to `fi`).
--- - `nfkd`: Compatibility decomposition.
export type Form = "nfc" | "nfd" | "nfkc" | "nfkd"

local unicode: {
	--- Normalise `s` to a Unicode normalisation form. C-forms compose combining sequences, D-forms decompose them;
	--- the K-forms also fold compatibility characters (`ﬁ` to `fi`, `①` to `1`).
	---
	--- ```luau
	--- assert(unicode.normalize("e\u{0301}", "nfc") == "\u{e9}")
	--- assert(unicode.normalize("\u{FB01}", "nfkc") == "fi")
	--- ```
	normalize: (s: string, form: Form) -> string,
	--- Default Unicode case fold of `s` for caseless comparison (UAX #44): `ß` becomes `ss`, final and medial sigma
	--- become `σ`. A comparison key: fold both sides and compare, do not display the result.
	---
	--- ```luau
	--- assert(unicode.fold("STRASSE") == unicode.fold("stra\u{df}e"))
	--- ```
	fold: (s: string) -> string,
	--- Canonical caseless match of `a` and `b` (UAX #44 D145): equal ignoring case and ignoring
	--- canonical-equivalent spellings of combining marks. The robust default for comparing user-supplied text.
	caseless_eq: (a: string, b: string) -> boolean,
	--- Split `s` into extended grapheme clusters, the user-perceived characters (UAX #29). A flag emoji or a base
	--- letter with its combining accent is one element, not its component codepoints.
	---
	--- ```luau
	--- assert(#unicode.graphemes("a\u{1F44D}\u{1F3FD}b") == 3)
	--- ```
	graphemes: (s: string) -> { string },
	--- Count the extended grapheme clusters in `s` (UAX #29) without building them: the user-perceived length,
	--- which `#s` (bytes) and the codepoint count both miss.
	grapheme_count: (s: string) -> number,
	--- The `General_Category` of the codepoint `ch`.
	---
	--- ```luau
	--- assert(unicode.category("A") == "Lu")
	--- assert(unicode.category("1") == "Nd")
	--- ```
	category: (ch: Codepoint) -> Category,
	--- `true` when `s` is not empty and every codepoint has the Unicode Alphabetic property: letters plus
	--- letter-numbers such as Roman numerals (broader than Python's `isalpha`). The empty string is `false`.
	is_alphabetic: (s: string) -> boolean,
	--- `true` when `s` is not empty and every codepoint is in a Number category (Nd, Nl or No). Narrower than
	--- Python's `isnumeric`: the CJK numeral 一 is a letter (Lo). The empty string is `false`.
	is_numeric: (s: string) -> boolean,
	--- Terminal display width of `s` in columns (Unicode East-Asian Width): wide and fullwidth CJK count as 2,
	--- zero-width and most combining marks as 0. Use it to align text, not `#s` or the grapheme count.
	---
	--- ```luau
	--- assert(unicode.width("\u{4E16}\u{754C}") == 4)
	--- ```
	width: (s: string) -> number,
} = nil :: any

return unicode
