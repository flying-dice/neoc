--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/archive")`.

--- The kinds of `ArchiveError`.
export type ArchiveErrorKind = "io" | "not_a_file_or_directory" | "invalid_name" | "write_failed" | "compression_mismatch" | "invalid_pattern" | "max_output_size_zero" | "corrupt" | "unsafe_entry" | "unsafe_link" | "too_large" | "not_found" | "unsupported"

--- Why an archive could not be made, read or extracted.
export type ArchiveError =
	--- A file or a directory on disk could not be read or written.
	{ kind: "io", path: string, reason: string, message: string, op: string }
	--- Something to archive is neither a file nor a directory.
	| { kind: "not_a_file_or_directory", path: string, message: string, op: string }
	--- An entry cannot be written under this name (`..`, an absolute path), or its file could not be added.
	| { kind: "invalid_name", name: string, reason: string, message: string, op: string }
	--- The archive could not be written.
	| { kind: "write_failed", reason: string, message: string, op: string }
	--- `compression` is not what the file's extension says.
	| { kind: "compression_mismatch", path: string, compression: Compression, extension: Compression, message: string, op: string }
	--- An `include` pattern is not a glob.
	| { kind: "invalid_pattern", pattern: string, reason: string, message: string, op: string }
	--- `max_output_size` is 0, which nothing fits.
	| { kind: "max_output_size_zero", message: string, op: string }
	--- The bytes are not an archive of this format, or are damaged.
	| { kind: "corrupt", reason: string, message: string, op: string }
	--- An entry's name would be written outside the destination, or is not a path. Nothing more is extracted.
	| { kind: "unsafe_entry", name: string, reason: string, message: string, op: string }
	--- A symlink or a hard link points outside the destination. Nothing more is extracted.
	| { kind: "unsafe_link", name: string, target: string, reason: string, message: string, op: string }
	--- The archive expands to more than `max_output_size`.
	| { kind: "too_large", max_output_size: number, message: string, op: string }
	--- The archive has no entry of this name.
	| { kind: "not_found", name: string, message: string, op: string }
	--- An entry is of a kind this platform cannot extract.
	| { kind: "unsupported", name: string, reason: string, message: string, op: string }

--- How a tar is compressed.
--- - `none`: Not at all: a plain `.tar`.
--- - `gzip`: gzip: `.tar.gz`, `.tgz`.
--- - `zstd`: Zstandard: `.tar.zst`, `.tzst`.
export type Compression = "none" | "gzip" | "zstd"

--- An entry of an archive.
export type Entry = {
	--- Its name in the archive, with `/` between its parts.
	name: string,
	--- Its size in bytes, uncompressed.
	size: number,
	--- Its Unix permission bits; 0 when the archive has none.
	mode: number,
	--- When it was last modified, in seconds since the Unix epoch; 0 when the archive does not say.
	timestamp: number,
	--- Whether it is a directory.
	is_dir: boolean,
	--- Its compressed size over its size, for a zip entry that is not empty. `nil` for a tar, which is
	--- compressed as one stream.
	compression_ratio: number?,
}

--- How an archive is extracted.
export type ExtractOptions = {
	--- Extract only the entries whose name matches one of these `@neoc/glob` patterns. When not given, or empty:
	--- every entry.
	include: { string }?,
	--- The most bytes the archive may expand to; more is an error. When not given: 256 MiB.
	max_output_size: number?,
}

--- How one entry is read.
export type ReadOptions = {
	--- The most bytes that may be decompressed to reach and read the entry; more is an error. When not given:
	--- 256 MiB.
	max_output_size: number?,
}

--- A tar archive, compressed or not. `Tar.create` and `Tar.create_file` make one.
export type Tar = {
	--- The entries, in the archive's order.
	list: (self: Tar) -> ({ Entry }?, ArchiveError?),
	--- Write the entries under the directory `dest`; how many were written. An entry that would land outside
	--- `dest` stops the extraction with an error.
	---
	--- ```luau
	--- local tar = assert(archive.Tar.open("bundle.tar.gz"))
	--- local count = assert(tar:extract("out", { include = { "*.lua" } }))
	--- ```
	extract: (self: Tar, dest: string, options: ExtractOptions?) -> (number?, ArchiveError?),
	--- The content of the entry named `name`.
	read: (self: Tar, name: string, options: ReadOptions?) -> (string?, ArchiveError?),
}

--- The statics of `Tar`.
export type TarStatics = {
	--- The tar in the file at `path`: plain, gzip or zstd, as its first bytes say.
	open: (path: string) -> (Tar?, ArchiveError?),
	--- The tar that `bytes` are: plain, gzip or zstd, as its first bytes say. It is read when it is used.
	---
	--- ```luau
	--- local tar = archive.Tar.from_bytes(response_body)
	--- for _, entry in assert(tar:list()) do
	---     print(entry.name, entry.size)
	--- end
	--- ```
	from_bytes: (bytes: string | buffer) -> Tar,
	--- A tar of the files and directories `entries` name, as bytes.
	---
	--- ```luau
	--- local bytes = assert(archive.Tar.create({
	---     { path = "src", archive_path = "app/src" },
	---     { path = "README.md" },
	--- }, { compression = "gzip" }))
	--- ```
	create: (entries: { TarEntry }, options: TarOptions?) -> (string?, ArchiveError?),
	--- Write a tar of the files and directories `entries` name to `path`, compressed as its extension says
	--- (`.tar.gz`, `.tgz`, `.tar.zst`, `.tzst`; not at all otherwise).
	create_file: (path: string, entries: { TarEntry }, options: TarOptions?) -> (boolean?, ArchiveError?),
}

--- A file or a directory to put in a tar.
export type TarEntry = {
	--- Where it is on disk. A directory is every file under it.
	path: string,
	--- Its name in the archive (a directory's files are named under it). When not given: `path`.
	archive_path: string?,
}

--- How a tar is made.
export type TarOptions = {
	--- How to compress it. When not given: not at all for `create`, and as the file's extension says for
	--- `create_file`.
	compression: Compression?,
	--- What to take off the front of every name in the archive: `src/` turns `src/main.rs` into `main.rs`.
	strip_prefix: string?,
}

--- A zip archive. `Zip.create` and `Zip.create_file` make one.
export type Zip = {
	--- The entries, in the archive's order.
	list: (self: Zip) -> ({ Entry }?, ArchiveError?),
	--- Write the entries under the directory `dest`; how many were written. An entry that would land outside
	--- `dest` stops the extraction with an error.
	extract: (self: Zip, dest: string, options: ExtractOptions?) -> (number?, ArchiveError?),
	--- The content of the entry named `name`.
	read: (self: Zip, name: string, options: ReadOptions?) -> (string?, ArchiveError?),
}

--- The statics of `Zip`.
export type ZipStatics = {
	--- The zip in the file at `path`.
	open: (path: string) -> (Zip?, ArchiveError?),
	--- The zip that `bytes` are. It is read when it is used.
	from_bytes: (bytes: string | buffer) -> Zip,
	--- A zip of `entries`, each a name and its content, as bytes. The entries are written in the order of
	--- their names.
	---
	--- ```luau
	--- local bytes = assert(archive.Zip.create({ ["a.txt"] = "alpha", ["dir/b.txt"] = "beta" }))
	--- local zip = archive.Zip.from_bytes(bytes)
	--- assert(zip:read("dir/b.txt") == "beta")
	--- ```
	create: (entries: { [string]: string | buffer }) -> (string?, ArchiveError?),
	--- Write a zip of the files and directories at `paths` to `path`. Each is named in the archive as it is
	--- given, a directory's files under it.
	create_file: (path: string, paths: { string }, options: ZipOptions?) -> (boolean?, ArchiveError?),
}

--- How a zip is made from files.
export type ZipOptions = {
	--- What to take off the front of every name in the archive.
	strip_prefix: string?,
}

local archive: {
	Tar: TarStatics,
	Zip: ZipStatics,
} = nil :: any

return archive
