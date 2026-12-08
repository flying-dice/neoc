--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/csv")`.
local io = require("./io")

--- A stream of `T` that may end in an error `E`.
type mlua_Stream<T, E> = {
	--- The next item: `(item, nil)`, `(nil, error)`, or `(nil, nil)` at the end. Yields while it waits.
	next: (self: mlua_Stream<T, E>) -> (T?, E?),
	--- An iterator over the items for a `for` loop: the stream's error is raised.
	items: (self: mlua_Stream<T, E>) -> () -> T?,
	--- Stops reading: later `next` calls return `(nil, nil)`.
	close: (self: mlua_Stream<T, E>) -> (),
}

--- A value to write: text as it is, a number the shortest way that reads back, a boolean as `true` / `false`.
export type Cell = string | number | boolean

--- What a typed column's fields become.
--- - `number`: A number, as Rust reads one (`1`, `-2.5`, `1e3`).
--- - `boolean`: `true` / `1` or `false` / `0`, in any case.
export type ColumnType = "number" | "boolean"

--- The kinds of `CsvError`.
export type CsvErrorKind = "unequal_lengths" | "duplicate_header" | "unknown_column" | "cannot_coerce" | "invalid_utf8" | "io" | "malformed"

--- Why a text could not be read as CSV.
export type CsvError =
	--- A row has more or fewer fields than the first one.
	{ kind: "unequal_lengths", line: number, found: number, expected: number, text: string, message: string, op: string }
	--- Two columns of the header row have the same name.
	| { kind: "duplicate_header", header: string, text: string, message: string, op: string }
	--- `types` names a column the header row does not have.
	| { kind: "unknown_column", column: string, message: string, op: string }
	--- A field of a typed column is not what the type reads.
	| { kind: "cannot_coerce", line: number, column: string, value: string, expected: ColumnType, message: string, op: string }
	--- A header, or a field of a typed column, is not UTF-8.
	| { kind: "invalid_utf8", line: number, reason: string, message: string, op: string }
	--- The `@neoc/io` reader the text comes from failed.
	| { kind: "io", reason: string, message: string, op: string }
	--- Anything else the reader refuses.
	| { kind: "malformed", reason: string, message: string, op: string }

--- A field of a record: the text as written, or what its column's type reads it as.
export type Field = number | boolean | string

--- The dialect `parse` and `rows` read.
export type ReadOptions = {
	--- What separates fields. Default: `","`.
	delimiter: Symbol?,
	--- What quotes a field. Default: `"\""`.
	quote: Symbol?,
	--- What escapes a quote inside a quoted field; the quote itself (doubled) when not given.
	escape: Symbol?,
	--- A line that starts with this is skipped; no comments when not given.
	comment: Symbol?,
}

--- CSV read from a `@neoc/io` reader as it comes, front to back: `rows` and `records` give what was not read yet.
--- It keeps the `@neoc/io` reader to itself until it is no longer used.
export type Reader = {
	--- The header row: the next row when none was read as one yet (the first row, before anything else is
	--- read), and the same names from then on.
	headers: (self: Reader) -> ({ string }?, CsvError?),
	--- The rows not read yet one at a time, each a list of its fields. The stream ends at the first error.
	rows: (self: Reader) -> mlua_Stream<{ string }, CsvError>,
	--- The rows not read yet one at a time, each a record keyed by the header row (which is read first when
	--- `headers` has not). Fields are strings, except those of the columns `opts.types` names. The stream ends
	--- at the first error.
	records: (self: Reader) -> mlua_Stream<{ [string]: Field }, CsvError>,
}

--- The kinds of `ReaderError`.
export type ReaderErrorKind = "in_use"

--- Why a `@neoc/io` reader cannot be read as CSV.
export type ReaderError =
	--- Another CSV reader is reading from it; it is free again once that one is no longer used.
	{ kind: "in_use", message: string, op: string }

--- The dialect `parse_records` and `records` read, and the types of its columns.
export type RecordOptions = {
	--- What separates fields. Default: `","`.
	delimiter: Symbol?,
	--- What quotes a field. Default: `"\""`.
	quote: Symbol?,
	--- What escapes a quote inside a quoted field; the quote itself (doubled) when not given.
	escape: Symbol?,
	--- A line that starts with this is skipped; no comments when not given.
	comment: Symbol?,
	--- Columns to read as something other than a string, by header. An empty field of a typed column is
	--- left out of its record. Default: `{}`.
	types: { [string]: ColumnType }?,
}

--- A row to write: one value per header in order, or a record whose values are looked up by header (a missing
--- one is an empty field, and keys that are not headers are ignored).
export type Row = { Cell } | { [string]: Cell }

--- A one-character symbol of the dialect (a delimiter, a quote): a single ASCII character.
export type Symbol = string

--- The kinds of `WriteError`.
export type WriteErrorKind = "no_headers" | "wrong_length" | "finished" | "rejected"

--- Why rows could not be written as CSV.
export type WriteError =
	--- The header list is empty.
	{ kind: "no_headers", message: string, op: string }
	--- A positional row does not have one value per header.
	| { kind: "wrong_length", found: number, expected: number, message: string, op: string }
	--- The writer was already finished.
	| { kind: "finished", message: string, op: string }
	--- Anything else the writer refuses.
	| { kind: "rejected", reason: string, message: string, op: string }

--- The dialect `stringify` and `writer` write.
export type WriteOptions = {
	--- What separates fields. Default: `","`.
	delimiter: Symbol?,
	--- What quotes a field that needs it. Default: `"\""`.
	quote: Symbol?,
}

--- CSV text being written row by row, in memory, until `finish`.
export type Writer = {
	--- Append a row: one value per header in order, or a record looked up by header.
	row: (self: Writer, values: Row) -> (boolean?, WriteError?),
	--- The text written so far. The writer takes no more rows, and a second `finish` is an error.
	finish: (self: Writer) -> (string?, WriteError?),
}

local csv: {
	--- Every row of `text`, each a list of its fields. Rows must all have as many fields as the first.
	---
	--- ```luau
	--- local rows = assert(csv.parse("a,b\n1,2"))
	--- assert(rows[1][1] == "a" and rows[2][2] == "2")
	--- local _, err = csv.parse("a,b\n1,2,3")
	--- assert(err ~= nil and err.kind == "unequal_lengths" and err.line == 2)
	--- ```
	parse: (text: string | buffer, opts: ReadOptions?) -> ({ { string } }?, CsvError?),
	--- Every row of `text` after its header row, each a record keyed by header. Fields are strings, except those
	--- of the columns `opts.types` names.
	---
	--- ```luau
	--- local people = assert(csv.parse_records("name,age\nada,36\ngrace,", { types = { age = "number" } }))
	--- assert(people[1].name == "ada" and people[1].age == 36 and people[2].age == nil)
	--- ```
	parse_records: (text: string | buffer, opts: RecordOptions?) -> ({ { [string]: Field } }?, CsvError?),
	--- The rows of `text` one at a time, each a list of its fields. The stream ends at the first error.
	---
	--- ```luau
	--- local fields = 0
	--- for row in csv.rows("a,b\n1,2"):items() do
	---     fields += #row
	--- end
	--- assert(fields == 4)
	--- ```
	rows: (text: string | buffer, opts: ReadOptions?) -> mlua_Stream<{ string }, CsvError>,
	--- The rows of `text` after its header row one at a time, each a record keyed by header. The stream ends at
	--- the first error.
	---
	--- ```luau
	--- local stream = csv.records("name,age\nada,36")
	--- local person = assert(stream:next())
	--- assert(person.name == "ada" and person.age == "36")
	--- assert(stream:next() == nil)
	--- ```
	records: (text: string | buffer, opts: RecordOptions?) -> mlua_Stream<{ [string]: Field }, CsvError>,
	--- Read CSV from a `@neoc/io` reader as it comes, without holding the whole text.
	---
	--- ```luau
	--- local io = require("@neoc/io")
	--- local people = assert(csv.reader(io.from_string("name,age\nada,36\ngrace,45"), { types = { age = "number" } }))
	--- assert(table.concat(assert(people:headers()), "|") == "name|age")
	--- local total = 0
	--- for person in people:records():items() do
	---     total += person.age :: number
	--- end
	--- assert(total == 81)
	--- ```
	reader: (handle: io.Reader, opts: RecordOptions?) -> (Reader?, ReaderError?),
	--- `rows` as CSV text under a header row: `headers` names the columns and gives their order.
	---
	--- ```luau
	--- local text = assert(csv.stringify({ { name = "ada", age = 36 }, { "grace", 45 } }, { "name", "age" }))
	--- assert(text == "name,age\nada,36\ngrace,45\n")
	--- ```
	stringify: (rows: { Row }, headers: { string }, opts: WriteOptions?) -> (string?, WriteError?),
	--- A writer whose text starts with the header row `headers`.
	---
	--- ```luau
	--- local w = assert(csv.writer({ "test", "status" }))
	--- assert(w:row({ "login", "PASS" }))
	--- assert(w:row({ test = "signup", status = "FAIL" }))
	--- assert(w:finish() == "test,status\nlogin,PASS\nsignup,FAIL\n")
	--- ```
	writer: (headers: { string }, opts: WriteOptions?) -> (Writer?, WriteError?),
} = nil :: any

return csv
