--!strict
-- GENERATED from the schema of neoc 0.3.0 (mlua-ir). Do not edit: regenerate with
-- NEOC_REGENERATE=1 cargo test -p neoc-vm --lib types
-- The types of `require("@neoc/semver")`.

--- The kinds of `IncrementError`.
export type IncrementErrorKind = "overflow"

--- Why a version has no next one.
export type IncrementError =
	--- The number to raise is already the largest a version holds.
	{ kind: "overflow", level: Level, message: string, op: string }

--- Which part of a version `increment` raises.
--- - `major`: The next major version: `1.2.3` is `2.0.0`.
--- - `minor`: The next minor version: `1.2.3` is `1.3.0`.
--- - `patch`: The next patch: `1.2.3` is `1.2.4`, and a pre-release is its release (`1.2.3-rc.1` is `1.2.3`).
--- - `prerelease`: The next pre-release: `1.2.3` is `1.2.4-0`, `1.2.3-beta` is `1.2.3-beta.0`, `1.2.3-beta.1` is
--- `1.2.3-beta.2`.
export type Level = "major" | "minor" | "patch" | "prerelease"

--- How two versions order, by `SemVer`'s precedence.
--- - `less`: The first comes before the second.
--- - `equal`: Neither comes before the other (build metadata takes no part).
--- - `greater`: The first comes after the second.
export type Order = "less" | "equal" | "greater"

--- The kinds of `ParseError`.
export type ParseErrorKind = "invalid_version" | "invalid_range"

--- Why a text is not a version or a range.
export type ParseError =
	--- The text is not a `SemVer` 2.0.0 version (`1.2`, `v1.2.3`, `1.2.3-01`).
	{ kind: "invalid_version", text: string, reason: string, message: string, op: string }
	--- The text is not a range.
	| { kind: "invalid_range", text: string, reason: string, message: string, op: string }

--- A `SemVer` 2.0.0 version. `tostring` gives its canonical text.
export type Version = {
	--- The major number. Read-only.
	major: number,
	--- The minor number. Read-only.
	minor: number,
	--- The patch number. Read-only.
	patch: number,
	--- The pre-release identifiers (`beta.1`); `nil` for a release. Read-only.
	pre: string?,
	--- The build metadata (`build.42`); `nil` when there is none. Read-only.
	build: string?,
	--- How this orders against `other`, by precedence: build metadata takes no part.
	---
	--- ```luau
	--- local parse = semver.Version.parse
	--- local list = { assert(parse("2.0.0")), assert(parse("1.0.1")), assert(parse("1.0.1-rc.1")) }
	--- table.sort(list, function(a, b)
	---     return a:compare(b) == "less"
	--- end)
	--- assert(tostring(list[1]) == "1.0.1-rc.1" and tostring(list[3]) == "2.0.0")
	--- ```
	compare: (self: Version, other: Version) -> Order,
	--- Whether this and `other` have the same precedence: `1.0.0+a` equals `1.0.0+b`. (`==` on two versions
	--- asks whether they are the same object.)
	equals: (self: Version, other: Version) -> boolean,
	--- The next version at `level`, without build metadata. This version is not changed.
	---
	--- ```luau
	--- local v = assert(semver.Version.parse("1.2.3"))
	--- assert(tostring(assert(v:increment("minor"))) == "1.3.0" and tostring(v) == "1.2.3")
	--- assert(tostring(assert(v:increment("prerelease"))) == "1.2.4-0")
	--- ```
	increment: (self: Version, level: Level) -> (Version?, IncrementError?),
}

--- The statics of `Version`.
export type VersionStatics = {
	--- Read a version: `major.minor.patch`, then `-pre.release` and `+build` when it has them.
	---
	--- ```luau
	--- local v = assert(semver.Version.parse("1.2.3-beta.1+build.42"))
	--- assert(v.major == 1 and v.pre == "beta.1" and v.build == "build.42")
	--- local _, err = semver.Version.parse("1.2")
	--- assert(err ~= nil and err.kind == "invalid_version")
	--- ```
	parse: (text: string) -> (Version?, ParseError?),
}

--- A range of versions, in Cargo's syntax: `^1.2`, `~1.2.3`, `>=1.0.0, <2.0.0`, `=1.2.3`, `1.*`. `tostring` gives
--- its canonical text.
export type VersionReq = {
	--- Whether `version` is in the range. A pre-release is in a range only when the range names a pre-release
	--- of the same `major.minor.patch`.
	matches: (self: VersionReq, version: Version) -> boolean,
}

--- The statics of `VersionReq`.
export type VersionReqStatics = {
	--- Read a range.
	---
	--- ```luau
	--- local req = assert(semver.VersionReq.parse(">=1.0.0, <2.0.0"))
	--- assert(req:matches((assert(semver.Version.parse("1.5.0")))))
	--- local _, err = semver.VersionReq.parse("not-a-range")
	--- assert(err ~= nil and err.kind == "invalid_range")
	--- ```
	parse: (text: string) -> (VersionReq?, ParseError?),
}

local semver: {
	Version: VersionStatics,
	VersionReq: VersionReqStatics,
	--- Whether `text` is a `SemVer` 2.0.0 version.
	valid: (text: string) -> boolean,
	--- The version a loose text means: a leading `v` is dropped, a missing minor or patch is 0, build metadata and
	--- a fourth number are left out. `nil` when the text holds no number.
	---
	--- ```luau
	--- assert(tostring(semver.coerce("v1.2")) == "1.2.0")
	--- assert(tostring(semver.coerce("release-1.2.3.4+build")) == "1.2.3")
	--- assert(semver.coerce("latest") == nil)
	--- ```
	coerce: (text: string) -> Version?,
	--- How version `a` orders against version `b`, both as text, by precedence.
	---
	--- ```luau
	--- assert(semver.compare("1.0.0-rc.1", "1.0.0") == "less")
	--- ```
	compare: (a: string, b: string) -> (Order?, ParseError?),
	--- Whether `version` is in `range`, both as text. An error is a text that does not parse, never a version
	--- outside the range.
	---
	--- ```luau
	--- assert(semver.satisfies("1.2.3", "^1.0.0") == true)
	--- assert(semver.satisfies("2.0.0", "^1.0.0") == false)
	--- ```
	satisfies: (version: string, range: string) -> (boolean?, ParseError?),
} = nil :: any

return semver
