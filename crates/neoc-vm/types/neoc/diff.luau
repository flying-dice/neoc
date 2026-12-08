--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/diff")`.

--- How the differences are found.
--- - `patience`: Patience diff: anchors on lines that occur once, which reads best for code.
--- - `myers`: Myers' shortest edit script.
export type Algorithm = "patience" | "myers"

--- The kinds of `ApplyError`.
export type ApplyErrorKind = "malformed_patch" | "starts_past_end" | "out_of_order" | "overrun" | "mismatch"

--- Why a patch does not apply to a text.
export type ApplyError =
	--- The patch is not a unified diff (what `parse_unified` would say).
	{ kind: "malformed_patch", reason: string, message: string, op: string }
	--- A hunk starts after the end of the text.
	| { kind: "starts_past_end", hunk: number, line: number, total: number, message: string, op: string }
	--- A hunk starts before the end of the previous one.
	| { kind: "out_of_order", hunk: number, line: number, cursor: number, message: string, op: string }
	--- A context or removed line is past the end of the text.
	| { kind: "overrun", hunk: number, line: number, change: Op, message: string, op: string }
	--- A context or removed line is not the line the text has.
	| { kind: "mismatch", hunk: number, line: number, change: Op, expected: string, found: string, message: string, op: string }

--- One piece of a change list.
export type Change = {
	--- What it does.
	op: Op,
	--- The text, with its line break when it ends a line.
	value: string,
}

--- How `lines`, `words` and `chars` compare.
export type ChangeOptions = {
	--- The algorithm; patience when not given. Default: `"patience"`.
	algorithm: Algorithm?,
}

--- The kinds of `ChangesError`.
export type ChangesErrorKind = "does_not_reconstruct"

--- Why a change list cannot be applied.
export type ChangesError =
	--- The `equal` and `delete` pieces do not add up to the original text.
	{ kind: "does_not_reconstruct", got: number, expected: number, message: string, op: string }

--- Which count of a hunk header disagrees with its body.
--- - `old_count`: The number of old lines (context and removed).
--- - `new_count`: The number of new lines (context and added).
export type Count = "old_count" | "new_count"

--- A run of changes with its context, and where it is in both texts.
export type Hunk = {
	--- The first line in the old text, counting from 1; when `old_count` is 0, the line before the gap (0 for
	--- before the first line), as GNU diff writes it.
	old_start: number,
	--- The number of old lines the hunk covers.
	old_count: number,
	--- The first line in the new text; the line before the gap when `new_count` is 0.
	new_start: number,
	--- The number of new lines the hunk covers.
	new_count: number,
	--- The lines in order.
	lines: { HunkLine },
}

--- One line of a hunk.
export type HunkLine = {
	--- Context (`equal`), a removed line or an added line.
	op: Op,
	--- The line as it is in the text: with its `\n`, or without it for a last line that has none.
	value: string,
}

--- What a change does to the old text.
--- - `equal`: The text is in both.
--- - `delete`: The text is in the old only.
--- - `insert`: The text is in the new only.
export type Op = "equal" | "delete" | "insert"

--- The kinds of `ParseError`.
export type ParseErrorKind = "not_unified" | "truncated" | "invalid_hunk_header" | "invalid_line" | "invalid_marker" | "count_mismatch"

--- Why text is not a unified diff.
export type ParseError =
	--- The text has no `---`, `+++` or `@@` line at its start.
	{ kind: "not_unified", message: string, op: string }
	--- There are file headers but no hunk after them (or the hunks are empty).
	| { kind: "truncated", message: string, op: string }
	--- A line starting with `@@` is not `@@ -a,b +c,d @@`.
	| { kind: "invalid_hunk_header", line: number, text: string, message: string, op: string }
	--- A hunk body line that starts with none of ` `, `-`, `+` and `\`.
	| { kind: "invalid_line", line: number, text: string, message: string, op: string }
	--- A `\ No newline at end of file` marker with no line before it.
	| { kind: "invalid_marker", line: number, message: string, op: string }
	--- A hunk header counts lines its body does not have.
	| { kind: "count_mismatch", line: number, field: Count, declared: number, observed: number, message: string, op: string }

--- A unified diff: the two labels and the hunks. No hunks means the texts are the same.
export type Patch = {
	--- The name of the old text.
	old_label: string,
	--- The name of the new text.
	new_label: string,
	--- The hunks in order.
	hunks: { Hunk },
}

--- How `unified` compares and labels.
export type UnifiedOptions = {
	--- The algorithm; patience when not given. Default: `"patience"`.
	algorithm: Algorithm?,
	--- The equal lines kept around each change (3 when not given). A value beyond any text is the whole text. Default: `3`.
	context: number?,
	--- The name of the old text in the `---` header. Default: `"a"`.
	old_label: string?,
	--- The name of the new text in the `+++` header. Default: `"b"`.
	new_label: string?,
}

local diff: {
	--- The line-level change list between `old` and `new`.
	---
	--- ```luau
	--- local changes = diff.lines("a\nb\nc\n", "a\nB\nc\n")
	--- assert(#changes == 4 and changes[2].op == "delete" and changes[3].value == "B\n")
	--- ```
	lines: (old: string, new: string, opts: ChangeOptions?) -> { Change },
	--- The word-level change list, tokenising on white space.
	words: (old: string, new: string, opts: ChangeOptions?) -> { Change },
	--- The character-level change list, over Unicode codepoints.
	chars: (old: string, new: string, opts: ChangeOptions?) -> { Change },
	--- Compute a unified diff of `old` and `new`, by lines.
	---
	--- ```luau
	--- local patch = diff.unified("a\nb\nc\n", "a\nB\nc\n", { old_label = "old.txt", new_label = "new.txt" })
	--- assert(#patch.hunks == 1 and patch.hunks[1].old_start == 1)
	--- assert(diff.format(patch):sub(1, 11) == "--- old.txt")
	--- ```
	unified: (old: string, new: string, opts: UnifiedOptions?) -> Patch,
	--- Write a patch as unified diff text, the form `patch` and `git apply` read. A line without its `\n` gets the
	--- `\ No newline at end of file` marker.
	---
	--- ```luau
	--- local patch = diff.unified("alpha\nbravo\n", "alpha\nBRAVO\n")
	--- assert(diff.apply("alpha\nbravo\n", diff.format(patch)) == "alpha\nBRAVO\n")
	--- ```
	format: (patch: Patch) -> string,
	--- Parse unified diff text into the same `Patch` record `unified` returns.
	---
	--- ```luau
	--- local patch = assert(diff.parse_unified("--- a\n+++ b\n@@ -1,1 +1,1 @@\n-x\n+y\n"))
	--- assert(patch.hunks[1].lines[2].value == "y\n")
	--- local _, err = diff.parse_unified("just some text\n")
	--- assert(err ~= nil and err.kind == "not_unified")
	--- ```
	parse_unified: (patch: string) -> (Patch?, ParseError?),
	--- Apply unified diff text to `original`. The context and removed lines must match `original` exactly.
	---
	--- ```luau
	--- local old, new = "alpha\nbravo\n", "alpha\nBRAVO\n"
	--- local patched = assert(diff.apply(old, diff.format(diff.unified(old, new))))
	--- assert(patched == new)
	--- local _, err = diff.apply("alpha\nOTHER\n", diff.format(diff.unified(old, new)))
	--- assert(err ~= nil and err.kind == "mismatch" and err.hunk == 1)
	--- ```
	apply: (original: string, patch: string) -> (string?, ApplyError?),
	--- Apply a change list: `original` is checked against its `equal` and `delete` pieces first, and the result is
	--- its `equal` and `insert` pieces.
	---
	--- ```luau
	--- local old, new = "alpha beta", "alpha BETA"
	--- assert(assert(diff.apply_changes(old, diff.words(old, new))) == new)
	--- ```
	apply_changes: (original: string, changes: { Change }) -> (string?, ChangesError?),
	--- Edit-ratio similarity in `[0, 1]` from a character-level patience diff: 1 for equal texts (two empty ones
	--- too), 0 when only one is empty.
	---
	--- ```luau
	--- assert(diff.similarity("abc", "abc") == 1)
	--- assert(diff.similarity("the quick brown fox", "the quick brown box") > 0.9)
	--- ```
	similarity: (a: string, b: string) -> number,
} = nil :: any

return diff
