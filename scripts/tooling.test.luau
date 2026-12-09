-- Unit tests for the path rules of scripts/tooling.luau, for Windows and for Unix on every host (each rule takes the platform):
--   scripts/lute.sh run scripts/tooling.test.luau
-- On Unix a backslash and a drive letter are legal parts of a file name and must not change a path's meaning.

local test = require("@std/test")
local runner = require("@std/test/runner")
local tooling = require("./tooling")

test.suite("paths", function(suite)
	suite:case("Windows: backslashes become slashes and a drive is absolute and kept", function(check)
		check.eq(tooling.slashes("F:\\neoc-alpha\\lute", true), "F:/neoc-alpha/lute")
		check.eq(tooling.isAbsolute("F:/neoc-alpha", true), true)
		check.eq(tooling.isAbsolute("scripts/x", true), false)
		check.eq(tooling.normalize("F:\\a\\b\\..\\c\\.\\d", true), "F:/a/c/d")
		check.eq(tooling.normalize("F:/My Repo/crates/../x", true), "F:/My Repo/x")
	end)
	suite:case("Windows: UNC and extended prefixes are kept whole and `..` stays inside them", function(check)
		check.eq(tooling.normalize("\\\\server\\share\\a\\..\\b", true), "//server/share/b")
		check.eq(tooling.normalize("//server/share/../../x", true), "//server/share/x")
		check.eq(tooling.normalize("\\\\?\\F:\\a\\b", true), "//?/F:/a/b")
		check.eq(tooling.normalize("F:/..", true), "F:/")
		check.eq(tooling.isAbsolute("//server/share", true), true)
	end)
	suite:case("Unix: a backslash and a drive letter are ordinary name characters", function(check)
		check.eq(tooling.slashes("/tmp/a\\b", false), "/tmp/a\\b")
		check.eq(tooling.isAbsolute("C:/x", false), false)
		check.eq(tooling.isAbsolute("/x", false), true)
		check.eq(tooling.normalize("/tmp/a\\b/../c:d", false), "/tmp/c:d")
		check.eq(tooling.normalize("//a//b/./c", false), "/a/b/c")
		check.eq(tooling.crateRelative("/w/crates/x/src/a\\b.rs", false), "crates/x/src/a\\b.rs")
	end)
	suite:case("a coverage source path in either separator is reduced to crates/...", function(check)
		check.eq(
			tooling.crateRelative("F:\\repo\\crates\\neoc-vm-lute-native\\system\\src\\lib.rs", true),
			"crates/neoc-vm-lute-native/system/src/lib.rs"
		)
		check.eq(tooling.crateRelative("/home/x/crates/a/crates/b/src/lib.rs", false), "crates/b/src/lib.rs")
		check.eq(tooling.crateRelative("/elsewhere/lib.rs", false), "/elsewhere/lib.rs")
	end)
end)

local ID = "path+file:///x#neoc-vm-lute-system@0.3.0"

local function metadata(manifest: string): any
	return {
		workspace_members = { "path+file:///x#neoc-vm-lute-system@0.3.0" },
		packages = {
			{ name = "neoc-vm-lute-system", id = "path+file:///x#neoc-vm-lute-system@0.3.0", manifest_path = manifest },
			{
				name = "serde",
				id = "registry+https://x#serde@1",
				manifest_path = "C:\\Users\\u\\.cargo\\registry\\serde\\Cargo.toml",
			},
		},
	}
end

test.suite("workspaceCrate", function(suite)
	local root = "F:/My Repo"
	suite:case("finds a member by its manifest path, with a drive, backslashes and a space", function(check)
		local m = metadata("F:\\My Repo\\crates\\neoc-vm-lute-native\\system\\Cargo.toml")
		check.eq(tooling.workspaceCrate(m, root, ID, true), "crates/neoc-vm-lute-native/system")
		check.eq(tooling.workspaceCrate(m, "f:\\my repo", ID, true), "crates/neoc-vm-lute-native/system")
	end)
	suite:case("refuses a near-miss path, a non-member, an unknown name and the root manifest", function(check)
		check.eq(tooling.workspaceCrate(metadata("F:\\My Repo2\\crates\\system\\Cargo.toml"), root, ID, true), nil)
		check.eq(tooling.workspaceCrate(metadata("F:/My Repo/crates/s/Cargo.toml"), root, "registry+https://x#serde@1", true), nil)
		check.eq(tooling.workspaceCrate(metadata("F:/My Repo/crates/s/Cargo.toml"), root, "path+file:///x#nope@1.0.0", true), nil)
		check.eq(tooling.workspaceCrate(metadata("F:/My Repo/Cargo.toml"), root, ID, true), nil)
	end)
	suite:case("matches the exact ID: another version of the name, and a bare name, are not the member", function(check)
		local m = metadata("F:/My Repo/crates/neoc-vm-lute-native/system/Cargo.toml")
		table.insert(m.packages, {
			name = "neoc-vm-lute-system",
			id = "registry+https://x#neoc-vm-lute-system@9.9.9",
			manifest_path = "C:/cache/neoc-vm-lute-system/Cargo.toml",
		})
		check.eq(tooling.workspaceCrate(m, root, "path+file:///x#neoc-vm-lute-system@0.3.0", true), "crates/neoc-vm-lute-native/system")
		check.eq(tooling.workspaceCrate(m, root, "registry+https://x#neoc-vm-lute-system@9.9.9", true), nil)
		check.eq(tooling.workspaceCrate(m, root, "neoc-vm-lute-system", true), nil)
		check.eq(tooling.workspaceCrate(m, root, "path+file:///x#neoc-vm-lute-system@0.3.1", true), nil)
	end)
	suite:case("on Unix the path is compared exactly, case included", function(check)
		local m = metadata("/w/crates/a/Cargo.toml")
		check.eq(tooling.workspaceCrate(m, "/w", ID, false), "crates/a")
		check.eq(tooling.workspaceCrate(m, "/W", ID, false), nil)
		check.eq(tooling.workspaceCrate(metadata("/w2/crates/a/Cargo.toml"), "/w", ID, false), nil)
	end)
end)

runner.runRegisteredTests()
