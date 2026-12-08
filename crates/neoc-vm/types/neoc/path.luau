--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/path")`.

--- The kinds of `AbsoluteError`.
export type AbsoluteErrorKind = "empty_path" | "current_dir"

--- Why a path cannot be made absolute.
export type AbsoluteError =
	--- The path is empty.
	{ kind: "empty_path", message: string, op: string }
	--- The path is relative and the current directory cannot be read (it is gone, say).
	| { kind: "current_dir", reason: string, message: string, op: string }

--- The kinds of `ExtensionError`.
export type ExtensionErrorKind = "separator"

--- Why a path cannot be given this extension.
export type ExtensionError =
	--- The extension holds a path separator, so it would name another file.
	{ kind: "separator", message: string, op: string }

local path: {
	--- The platform's preferred path separator: `"/"` on Unix, `"\\"` on Windows.
	separator: string,
	--- `base` and each of `parts` joined with the platform separator. A part that is absolute replaces everything
	--- before it (`join("a", "/b", "c")` is `"/b/c"`), as `Path::join` does. Does not normalise: `join("a", "..")`
	--- is `"a/.."`. With no parts it is `base`.
	---
	--- ```luau
	--- assert(path.join("a", "b", "c.txt") == "a" .. path.separator .. "b" .. path.separator .. "c.txt")
	--- ```
	join: (base: string, ...string) -> string,
	--- The path cleaned by text alone: `.` and repeated separators are dropped and `x/..` is folded away. A leading
	--- `..` of a relative path stays; a `..` at the root is dropped; an empty result is `"."`. It does not look at
	--- the disk, so with symlinks `a/link/..` is not necessarily `a`.
	---
	--- ```luau
	--- assert(path.normalize("a/./b/../c") == path.join("a", "c"))
	--- assert(path.normalize("") == ".")
	--- ```
	normalize: (path: string) -> string,
	--- The path without its last component, or `nil` for a root (`"/"`) and for an empty path. The parent of `"a"`
	--- is `""`.
	parent: (path: string) -> string?,
	--- The last component, or `nil` when the path ends in `..` or is a root. `file_name("a/b.txt")` is `"b.txt"`.
	file_name: (path: string) -> string?,
	--- The file name without its extension (`"b"` for `"a/b.txt"`; `".bashrc"` has no extension, so its stem is
	--- `".bashrc"`), or `nil` when there is no file name.
	file_stem: (path: string) -> string?,
	--- The extension without the dot (`"txt"` for `"a/b.txt"`), or `nil` when there is none.
	extension: (path: string) -> string?,
	--- The path with its extension replaced by `extension` (given without the dot); an empty `extension` removes
	--- it. A path with no file name is returned unchanged.
	---
	--- ```luau
	--- assert(path.with_extension("b.txt", "md") == "b.md")
	--- local _, err = path.with_extension("b.txt", "a/b")
	--- assert(err ~= nil and err.kind == "separator")
	--- ```
	with_extension: (path: string, extension: string) -> (string?, ExtensionError?),
	--- The path with its last component replaced by `name` (appended when the path has none). A `name` that is
	--- absolute or has several components is joined as `Path::with_file_name` does, so an absolute one replaces
	--- the whole path.
	with_file_name: (path: string, name: string) -> string,
	--- Whether the path is absolute for this platform (on Windows `"/a"` is not: it needs a drive).
	is_absolute: (path: string) -> boolean,
	--- The path made absolute by text alone: a relative path is joined to the current directory and `.` and
	--- repeated separators are dropped, and nothing is looked up on disk (a symlink stays a symlink, the path
	--- need not exist). On Unix `..` is kept; Windows folds it away by text, as its own paths do. Mirrors
	--- `std::path::absolute`.
	---
	--- ```luau
	--- assert(path.is_absolute((assert(path.absolute("x")))))
	--- local _, err = path.absolute("")
	--- assert(err ~= nil and err.kind == "empty_path")
	--- ```
	absolute: (path: string) -> (string?, AbsoluteError?),
	--- The components of a path, as `Path::components` yields them: a root or drive prefix first (`"/"`, `"C:"`),
	--- then each name, with `".."` kept and a `"."` only at the start (`components("/a/./b")` is
	--- `{ "/", "a", "b" }`).
	components: (path: string) -> { string },
	--- The path relative to `base`, or `nil` when `base` is not a prefix of it, compared component by component
	--- (`strip_prefix("/a/b/c", "/a/b")` is `"c"`, but `"/a/bc"` is not under `"/a/b"`).
	strip_prefix: (path: string, base: string) -> string?,
} = nil :: any

return path
