--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/fs")`.
local io = require("./io")
local time = require("./time")

--- What happened to a path.
--- - `create`: The path was made.
--- - `modify`: The path's content or metadata changed.
--- - `remove`: The path was removed.
--- - `rename`: The path is one end of a rename: the old name and the new name are each reported, not paired, and macOS
--- cannot tell which is which (check with `exists`).
--- - `overflow`: Changes were lost (more than 4096 were waiting, or the operating system's own buffer overflowed): rescan
--- the directory. The path is the watched directory.
export type Change = "create" | "modify" | "remove" | "rename" | "overflow"

--- One entry of a `read_dir` or `walk` listing.
export type DirEntry = {
	--- The entry's own name, as the filesystem has it (bytes on Unix, so it may not be UTF-8).
	file_name: string,
	--- The directory given to `read_dir` or `walk` joined with the entry's path under it.
	path: string,
	--- What the entry is; a symlink is `"symlink"`, not what it points at.
	kind: FileKind,
	--- How far below the listed directory the entry is: `1` for a direct child (always, for `read_dir`).
	depth: number,
}

--- One change inside a watched directory.
export type Event = {
	--- What happened.
	kind: Change,
	--- Where, under the path the watch was started with.
	path: string,
}

--- What a path is.
--- - `file`: A regular file.
--- - `dir`: A directory.
--- - `symlink`: A symbolic link: only where links are not followed (`symlink_metadata`, a listing).
--- - `other`: Anything else: a device, a FIFO, a socket.
export type FileKind = "file" | "dir" | "symlink" | "other"

--- The kinds of `FsError`.
export type FsErrorKind = "not_found" | "permission_denied" | "already_exists" | "not_empty" | "is_directory" | "not_a_directory" | "cross_device" | "invalid_input" | "read_only_filesystem" | "storage_full" | "unsupported" | "too_large" | "timed_out" | "other"

--- Why a filesystem operation failed. The kind means the same on every platform; `reason` is the operating
--- system's wording, for a person.
export type FsError =
	--- The path does not exist.
	{ kind: "not_found", path: string?, to: string?, reason: string, message: string, op: string }
	--- The process may not do this.
	| { kind: "permission_denied", path: string?, to: string?, reason: string, message: string, op: string }
	--- What was to be made is already there.
	| { kind: "already_exists", path: string?, to: string?, reason: string, message: string, op: string }
	--- The directory has entries.
	| { kind: "not_empty", path: string?, to: string?, reason: string, message: string, op: string }
	--- The path is a directory where a file was needed.
	| { kind: "is_directory", path: string?, to: string?, reason: string, message: string, op: string }
	--- The path, or a parent of it, is not a directory.
	| { kind: "not_a_directory", path: string?, to: string?, reason: string, message: string, op: string }
	--- The two paths are on different filesystems, and a rename cannot cross them (`move` can).
	| { kind: "cross_device", path: string?, to: string?, reason: string, message: string, op: string }
	--- The path or an argument is not one the operation takes: a NUL byte, an empty path, a file copied onto itself.
	| { kind: "invalid_input", path: string?, to: string?, reason: string, message: string, op: string }
	--- The filesystem is mounted read-only.
	| { kind: "read_only_filesystem", path: string?, to: string?, reason: string, message: string, op: string }
	--- The disk or the quota is full.
	| { kind: "storage_full", path: string?, to: string?, reason: string, message: string, op: string }
	--- The platform cannot do this (Unix permission bits on Windows).
	| { kind: "unsupported", path: string?, to: string?, reason: string, message: string, op: string }
	--- More than fits: a listing past its bound, a file past the filesystem's limit.
	| { kind: "too_large", path: string?, to: string?, reason: string, message: string, op: string }
	--- Nothing happened within the time allowed.
	| { kind: "timed_out", path: string?, to: string?, reason: string, message: string, op: string }
	--- Any other failure.
	| { kind: "other", path: string?, to: string?, reason: string, message: string, op: string }

--- What the filesystem says of one path.
export type Metadata = {
	--- What the path is.
	kind: FileKind,
	--- Size in bytes (for a directory, whatever the platform reports).
	len: number,
	--- Whether the permissions forbid writing: on Unix, no write bit at all; on Windows, the read-only attribute.
	readonly: boolean,
	--- Last modification, in seconds since the Unix epoch; absent if unavailable.
	modified: number?,
	--- Creation (birth) time, in seconds since the Unix epoch; absent where the platform or the filesystem does
	--- not record it (some Linux filesystems).
	created: number?,
	--- Last access, in seconds since the Unix epoch; absent if unavailable, and unreliable: many filesystems do
	--- not keep it up to date.
	accessed: number?,
	--- The Unix permission bits (`0o644` is `420`); absent on Windows.
	mode: number?,
}

--- What a removal does about a path that is not there.
export type RemoveOptions = {
	--- A missing path is not an error: the call returns `false`. Default: `false`.
	missing_ok: boolean?,
}

--- How `walk` walks.
export type WalkOptions = {
	--- How far down to go: `1` lists the directory's own entries, as `read_dir` does. Unlimited when not given.
	max_depth: number?,
}

--- What `watch` watches.
export type WatchOptions = {
	--- Watch the whole tree under the directory, not only its direct children. Default: `false`.
	recursive: boolean?,
}

--- A watch on a directory: `receive` gives its changes one by one.
export type Watcher = {
	--- Wait for the next change. Once the watcher is closed it returns `nil` (and no error), also to a call
	--- already waiting. A `timeout` ends the wait with `timed_out` (a zero one only takes what is already
	--- there); without one the call waits for as long as it takes. An error the watch reports is returned and
	--- the watch goes on. Other calls run while it waits.
	---
	--- ```luau
	--- local time = require("@neoc/time")
	--- local watcher = assert(fs.watch("."))
	--- local event, err = watcher:receive(time.Duration.zero())
	--- assert(event ~= nil or (err ~= nil and err.kind == "timed_out"))
	--- watcher:close()
	--- ```
	---
	--- Yields the calling coroutine while it waits.
	receive: (self: Watcher, timeout: time.Duration?) -> (Event?, FsError?),
	--- Stop watching: the operating system's watch is released, events not yet received are dropped, and every
	--- `receive`, waiting or later, returns `nil`. Closing again does nothing.
	close: (self: Watcher) -> (),
}

--- Files and directories. A failure is `nil` and an `FsError` whose `kind` means the same on every platform.
--- `copy`, `copy_dir`, `move`, `read_dir`, `remove_dir_all`, `walk`, `watch` and `Watcher:receive` wait
--- without blocking other calls; where Luau cannot yield (a metamethod, a `table.sort` comparator, a `string.gsub`
--- callback) they fail with the yield error and do nothing.
local fs: {
	--- Read the entire contents of `path`, as bytes. Mirrors `std::fs::read`.
	---
	--- ```luau
	--- local data, err = fs.read("no/such/file")
	--- assert(data == nil and err ~= nil and err.kind == "not_found")
	--- ```
	read: (path: string) -> (string?, FsError?),
	--- Write `data` to `path`, replacing any existing content. Mirrors `std::fs::write`.
	write: (path: string, data: string | buffer) -> (boolean?, FsError?),
	--- Open the file `path` for reading. Mirrors `std::fs::File::open`.
	open: (path: string) -> (io.Reader?, FsError?),
	--- Open the file `path` for writing: it is created, or emptied when it exists. What is written reaches the file
	--- at `flush`, or when the writer is collected. Mirrors `std::fs::File::create`.
	create: (path: string) -> (io.Writer?, FsError?),
	--- Open the file `path` for writing at its end, creating it when it does not exist. What is written reaches
	--- the file at `flush`, or when the writer is collected.
	append: (path: string) -> (io.Writer?, FsError?),
	--- Whether `path` exists, following symlinks: `false` for a missing path and for a dangling symlink. Any other
	--- failure to check is an error with its kind, not `false` (`permission_denied`, say). Use `symlink_metadata`
	--- to see a dangling link itself. Mirrors `std::fs::exists`.
	exists: (path: string) -> (boolean?, FsError?),
	--- Metadata of `path`, following symlinks (a dangling symlink is `not_found`). Mirrors `std::fs::metadata`.
	---
	--- ```luau
	--- local meta = assert(fs.metadata("."))
	--- assert(meta.kind == "dir")
	--- ```
	metadata: (path: string) -> (Metadata?, FsError?),
	--- Like `metadata`, but about the symlink itself when `path` is one (its `kind` is then `"symlink"`). Mirrors
	--- `std::fs::symlink_metadata`.
	symlink_metadata: (path: string) -> (Metadata?, FsError?),
	--- Set the Unix permission bits of `path` (through a symlink): `0o755` is `493`, at most `4095`
	--- (`invalid_input` past that). `unsupported` on Windows.
	set_mode: (path: string, mode: number) -> (boolean?, FsError?),
	--- Forbid or allow writing to `path` (through a symlink). `true` clears every write bit on Unix and sets the
	--- read-only attribute on Windows; `false` gives the owner (not group or others) write access on Unix.
	set_readonly: (path: string, readonly: boolean) -> (boolean?, FsError?),
	--- Create a single directory. Mirrors `std::fs::create_dir`: `already_exists` when the path exists,
	--- `not_found` when the parent is missing.
	create_dir: (path: string) -> (boolean?, FsError?),
	--- Create a directory and every missing ancestor. Mirrors `std::fs::create_dir_all`; succeeds if the directory
	--- already exists.
	create_dir_all: (path: string) -> (boolean?, FsError?),
	--- List the directory `path`: its entries sorted by name (Rust leaves the order unspecified), without `.` and
	--- `..`. A symlink is listed as `"symlink"`, not as what it points at. It is `not_found` for a missing path
	--- and `not_a_directory` for a file. The whole listing is read at once, and at most 1048576 entries
	--- (`too_large` past that). `walk` lists a whole tree; `@neoc/glob` matches patterns. Waits without blocking
	--- other calls.
	---
	--- Yields the calling coroutine while it waits.
	read_dir: (path: string) -> ({ DirEntry }?, FsError?),
	--- List everything under the directory `path`, recursively (the directory itself is not listed): depth first,
	--- the children of each directory sorted by name, so the order is the same on every platform. A symlink inside
	--- is listed and never entered, so a link loop cannot make a walk run for ever; `path` itself may be a symlink
	--- to a directory and is followed. It is `not_found` for a missing path and `not_a_directory` for a file; an
	--- unreadable subdirectory fails the whole walk with `permission_denied` and its path. At most 1048576 entries
	--- (`too_large` past that: walk the subdirectories separately). Waits without blocking other calls.
	---
	--- Yields the calling coroutine while it waits.
	walk: (path: string, opts: WalkOptions?) -> ({ DirEntry }?, FsError?),
	--- Copy the file `from` to the path `to` and return the number of bytes written. Mirrors `std::fs::copy`: `to`
	--- is created or replaced and takes the permission bits of `from`; a symlink given as `from` is resolved, and
	--- so is one at `to`. `to` is the new path of the copy, not a directory to copy into (`is_directory`); `from`
	--- must be a file (`is_directory` for a directory: use `copy_dir`); copying a file onto itself is
	--- `invalid_input` rather than emptying it. The parent of `to` must exist (`not_found`). Waits without blocking
	--- other calls.
	---
	--- Yields the calling coroutine while it waits.
	copy: (from: string, to: string) -> (number?, FsError?),
	--- Copy the directory `from` and everything under it to the new path `to`, and return the bytes of file data
	--- copied. `to` must not exist (`already_exists`; nothing is merged) and its parent must; a destination inside
	--- the source is `invalid_input`. Files keep their permission bits, and symlinks are recreated as symlinks
	--- with the target as stored, never followed. A failure part way removes the partial `to` again (best effort).
	--- A symlink given as `from` is resolved. Waits without blocking other calls.
	---
	--- Yields the calling coroutine while it waits.
	copy_dir: (from: string, to: string) -> (number?, FsError?),
	--- Rename or move `from` to `to` on the same filesystem, in one atomic step, as `std::fs::rename` does. An
	--- existing file or symlink at `to` is replaced; a directory replaces an empty directory only (`not_empty`
	--- otherwise); a file over a directory is `is_directory`, a directory over a file `not_a_directory`; a move
	--- across filesystems is `cross_device` (use `move_path`). A trailing separator or `.` on either path is
	--- dropped first, so a symlink is renamed as a link. Windows refuses a directory over an existing directory
	--- and a file over a directory (`permission_denied`) and cannot rename a file that is open.
	rename: (from: string, to: string) -> (boolean?, FsError?),
	--- Move `from` to `to`, with the rules of `rename`. When the two are on different filesystems it copies
	--- instead (a file, a symlink as a symlink, or a whole directory tree, never following a link) and removes
	--- `from` only after the copy completed. That case is not atomic: a failed copy leaves the source whole, and a
	--- file or symlink at `to` is replaced by renaming the finished copy over it. Waits without blocking other
	--- calls.
	---
	--- Yields the calling coroutine while it waits.
	move: (from: string, to: string) -> (boolean?, FsError?),
	--- Remove a file or a symlink (the link, never its target); `true` once removed. A directory is
	--- `is_directory`. Mirrors `std::fs::remove_file`; on Windows a read-only file or one that is open may be
	--- `permission_denied`.
	---
	--- ```luau
	--- assert(fs.remove_file("no/such/file", { missing_ok = true }) == false)
	--- ```
	remove_file: (path: string, opts: RemoveOptions?) -> (boolean?, FsError?),
	--- Remove an empty directory (`not_empty` otherwise; `remove_dir_all` removes a tree); `true` once removed. A
	--- symlink to a directory is `not_a_directory` (use `remove_file`), also when written `link/`; so is a file.
	remove_dir: (path: string, opts: RemoveOptions?) -> (boolean?, FsError?),
	--- Remove a directory and everything under it, children before parents; `true` once removed. Symlinks inside
	--- are deleted without being followed, so nothing outside the tree is touched. It refuses `/`, `.`, `..` and
	--- the empty path (`invalid_input`, a guard against a typo, not a security boundary) and a symlink to a
	--- directory (`not_a_directory`: use `remove_file`). A failure part way leaves what was not yet removed; once
	--- started it cannot be interrupted. Waits without blocking other calls.
	---
	--- Yields the calling coroutine while it waits.
	remove_dir_all: (path: string, opts: RemoveOptions?) -> (boolean?, FsError?),
	--- The absolute path of `path` with every symlink and `.`/`..` resolved; the path must exist (`not_found`). On
	--- Windows the result has the extended-length `\\?\` prefix. Mirrors `std::fs::canonicalize`; `path.absolute`
	--- makes a path absolute without touching the disk.
	canonicalize: (path: string) -> (string?, FsError?),
	--- The path the symlink `path` points to, as stored (possibly relative, possibly dangling). A path that is not
	--- a symlink is `invalid_input`. Mirrors `std::fs::read_link`.
	read_link: (path: string) -> (string?, FsError?),
	--- Create the symlink `link` pointing at `target` (stored as given; it need not exist). `already_exists` when
	--- `link` exists. On Windows creating a symlink needs the privilege to do so (`permission_denied` otherwise),
	--- and the kind of link (file or directory) follows what `target` is when it is created.
	symlink: (target: string, link: string) -> (boolean?, FsError?),
	--- Watch the directory `path` for changes; read them with `watcher:receive()`. It is `not_found` for a missing
	--- path and `not_a_directory` for a file. The watch is the operating system's (inotify, `FSEvents`,
	--- `ReadDirectoryChangesW`), so the directory is not rescanned. Events are not deduplicated or debounced, and one
	--- change can be reported as several; a rename is one event per path. The watch stops at `watcher:close()`,
	--- when the watcher is collected, and when the engine shuts down. Starting a recursive watch on Linux adds one
	--- watch per directory of the tree. Waits without blocking other calls.
	---
	--- Yields the calling coroutine while it waits.
	watch: (path: string, opts: WatchOptions?) -> (Watcher?, FsError?),
} = nil :: any

return fs
