--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/mime")`.

--- The kinds of `MimeError`.
export type MimeErrorKind = "invalid_mime"

--- Why a MIME type could not be read.
export type MimeError =
	--- The text is not a MIME type (`type/subtype`).
	{ kind: "invalid_mime", mime_type: string, reason: string, message: string, op: string }

local mime: {
	--- The MIME type of a file extension, with or without its leading dot; `nil` when the extension is not known.
	---
	--- ```luau
	--- assert(mime.from_extension(".json") == "application/json")
	--- assert(mime.from_extension("html") == "text/html")
	--- assert(mime.from_extension(".zzzzz") == nil)
	--- ```
	from_extension: (ext: string) -> string?,
	--- A file extension (with its dot) for a MIME type: the one in `prefs` if it has one, else a canonical one
	--- (`.jpg` for `image/jpeg`), else the first the database lists; `nil` when none is known. Text that is not a
	--- MIME type is an error.
	---
	--- ```luau
	--- assert(assert(mime.to_extension("text/html")) == ".html")
	--- assert(assert(mime.to_extension("text/html", { ["text/html"] = ".xhtml" })) == ".xhtml")
	--- local _, err = mime.to_extension("not-a-mime")
	--- assert(err ~= nil and err.kind == "invalid_mime")
	--- ```
	to_extension: (mime_type: string, prefs: { [string]: string }?) -> (string?, MimeError?),
	--- The MIME type of a file name or path, from its extension; `nil` when it has none or it is not known.
	---
	--- ```luau
	--- assert(mime.detect("archive.tar.gz") == "application/gzip")
	--- assert(mime.detect("Makefile") == nil)
	--- ```
	detect: (filename: string) -> string?,
} = nil :: any

return mime
