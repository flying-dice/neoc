--!nocheck
-- Story 004: Deploy as a zip, a tarball or a single file (port of test_004_package_forms.py).

local helpers = require("./helpers")
local proc = require("../harness/proc")
local archive = require("../harness/archive")

local STORY = { "neocloud", "004" }
local HTTP, echo_app, make_bundle, make_targz, make_zip = helpers.HTTP, helpers.echo_app, helpers.make_bundle, helpers.make_targz, helpers.make_zip
local manifest, routed, write_tree = helpers.manifest, helpers.routed, helpers.write_tree

local MAIN = routed(
	[[
  if req.path == "/" then return require("util").name .. ":" .. require("lib.slug").make("A B") end
]],
	"local http2 = 0"
)
local FILES = {
	["neocloud.json"] = manifest({ apis = HTTP }),
	["main.luau"] = MAIN,
	["util.luau"] = 'return { name = "util" }',
	["lib/slug.luau"] = 'return { make = function(s) return string.lower((string.gsub(s, " ", "-"))) end }',
	["public/hi.txt"] = "hi",
}
local EXPECT = "util:a-b"

local MiB = 1024 * 1024

local function bundleOf(): string
	-- a bundle carries its modules inside (what `neoc bundle` writes): one file, a header and the entry
	local code = [[local http = require("neocloud:http")
http.on_request(function(req)
  if req.path == "/hi.txt" then return "hi" end
  return "util:a-b"
end)
]]
	return make_bundle(code, { apis = HTTP })
end

--- The names of the files of the app's newest revision.
local function revisionFiles(node: any, app: string): { [string]: boolean }
	local rev = node:get(`/api/apps/{app}/deployments`).data.revisions[1].id
	local data = node:get(`/api/apps/{app}/deployments/{rev}`).data
	local out = {}
	for k in data.bundle.files do
		out[k] = true
	end
	return out
end

local function ok200(r: any): boolean
	return r.status == 200
end

return function(spec)
	spec.test("the same app as a folder a zip a tarball and a bundle is the same live app", { story = STORY, ac = 1 }, function(t)
		-- The same app deployed as a folder, a `.zip`, a `.tar.gz` or a bundle file gives the same live app.
		local node = t.node()
		local tmp = t:tmp()
		local results = {}
		local folder = node:unique("f-dir")
		write_tree(`{tmp}/{folder}`, FILES)
		spec.eq(node:cli({ "deploy", `{tmp}/{folder}`, "--grant-declared" }).returncode, 0)
		table.insert(results, { "folder", folder })
		local z = node:unique("f-zip")
		proc.write(`{tmp}/{z}.zip`, make_zip(FILES))
		spec.eq(node:cli({ "deploy", `{tmp}/{z}.zip`, "--grant-declared" }).returncode, 0)
		table.insert(results, { "zip", z })
		local tg = node:unique("f-tgz")
		proc.write(`{tmp}/{tg}.tar.gz`, make_targz(FILES))
		spec.eq(node:cli({ "deploy", `{tmp}/{tg}.tar.gz`, "--grant-declared" }).returncode, 0)
		table.insert(results, { "tar.gz", tg })
		local b = node:unique("f-bundle")
		proc.write(`{tmp}/{b}.luau`, bundleOf())
		local r = node:cli({ "deploy", `{tmp}/{b}.luau`, "--grant-declared" })
		spec.eq(r.returncode, 0, r.stderr)
		table.insert(results, { "bundle", b })
		for _, pair in results do
			local form, app = pair[1], pair[2]
			local got = node:wait_app(app, ok200)
			spec.ok(got ~= nil and got.data == EXPECT, form .. ": " .. tostring(node:app(app)))
			spec.eq(node:app(app, "/hi.txt").data, "hi", form)
		end
	end)

	spec.test("the api takes each form as the body", { story = STORY, ac = 1 }, function(t)
		-- ...the API accepts all four forms.
		local node = t.node()
		local forms = {
			{ "zip", make_zip(FILES), "application/zip" },
			{ "tgz", make_targz(FILES), "application/gzip" },
			{ "bundle", bundleOf(), "text/plain" },
		}
		for _, form in forms do
			local name, blob, ctype = form[1], form[2], form[3]
			local app = node:unique("api-" .. name)
			local r = node:deploy_package(app, blob, ctype)
			spec.eq(r.status, 201, name .. ": " .. tostring(r))
			spec.eq(node:wait_app(app, ok200).data, EXPECT)
		end
	end)

	spec.test("a package over 64 MiB is refused with the limit", { story = STORY, ac = 2 }, function(t)
		-- A package over 64 MiB ... is refused with the limit it broke.
		local node = t.node()
		local blob = string.rep("\0", 65 * MiB)
		local r = node:deploy_package(node:unique("big"), blob, "application/gzip", "")
		spec.ok(r.status == 400 or r.status == 413, r)
		spec.ok(spec.contains(r.error, "64") or spec.contains(r.error, "MiB") or r.status == 413, r)
	end)

	spec.test("over 32 MiB of files is refused with the limit", { story = STORY, ac = 2 }, function(t)
		-- ...over 32 MiB of files ... is refused with the limit it broke.
		local node = t.node()
		local blob = make_targz({ ["main.luau"] = echo_app(), ["public/big.txt"] = string.rep("a", 33 * MiB) })
		spec.ok(#blob < 64 * MiB)
		local r = node:deploy_package(node:unique("files32"), blob, "application/gzip", "")
		spec.eq(r.status, 400, r)
		spec.has(r.error, "32", r)
	end)

	spec.test("over 2000 entries is refused with the limit", { story = STORY, ac = 2 }, function(t)
		-- ...over 2,000 entries ... is refused with the limit it broke.
		local node = t.node()
		local files = { ["main.luau"] = echo_app() }
		for i = 0, 2099 do
			files[`public/f{i}.txt`] = "x"
		end
		local r = node:deploy_package(node:unique("entries"), make_targz(files), "application/gzip", "")
		spec.eq(r.status, 400, r)
		spec.ok(spec.contains(r.error, "2,000") or spec.contains(r.error, "2000"), r)
	end)

	spec.test("an unreadable archive is refused", { story = STORY, ac = 2 }, function(t)
		-- ...or that is not a readable archive is refused.
		local node = t.node()
		local r = node:deploy_package(node:unique("junk"), "PK\3\4 this is not a zip", "application/zip", "")
		spec.ok(r.status == 400 and r.error ~= "", r)
		r = node:deploy_package(node:unique("junk"), "\31\139\8 not a tarball", "application/gzip", "")
		spec.ok(r.status == 400 and r.error ~= "", r)
	end)

	spec.test("paths over 240 characters are refused", { story = STORY, ac = 2 }, function(t)
		-- The 240-character path limit of design 009.
		local node = t.node()
		local r = node:deploy_package(
			node:unique("longpath"),
			make_zip({ ["main.luau"] = echo_app(), [`public/{string.rep("x", 250)}.txt`] = "x" }),
			"application/zip",
			""
		)
		spec.eq(r.status, 400, r)
	end)

	spec.test("links and hidden files are left out without an error", { story = STORY, ac = 3 }, function(t)
		-- Links and hidden files and folders (dot-files, `node_modules`, `__MACOSX`) are never part of the app: they are
		-- left out without an error.
		local node = t.node()
		local blob = archive.targz({
			{ "main.luau", echo_app("ok") },
			{ "neocloud.json", manifest({ apis = HTTP }) },
			{ ".secret.luau", "x" },
			{ ".hidden/inner.luau", "x" },
			{ "node_modules/dep.luau", "x" },
			{ "__MACOSX/main.luau", "x" },
			{ "public/.env", "nope" },
			{ "link.luau", "", "/etc/passwd" }, -- a symbolic link
		})
		local app = node:unique("hidden")
		local r = node:deploy_package(app, blob, "application/gzip")
		spec.eq(r.status, 201, r)
		local kept = revisionFiles(node, app)
		spec.ok(kept["main.luau"])
		local bad = {}
		for k in kept do
			if
				string.sub(k, 1, 1) == "."
				or spec.contains(k, "node_modules")
				or spec.contains(k, "__MACOSX")
				or spec.contains(k, "/.")
				or k == "link.luau"
			then
				table.insert(bad, k)
			end
		end
		spec.eq(bad, {}, kept)
	end)

	spec.test("only luau modules and public files are kept", { story = STORY, ac = 4 }, function(t)
		-- Only Luau modules (`.luau`, `.lua`) and files under `public/` are kept.
		local node = t.node()
		local files = {
			["main.luau"] = echo_app(), ["neocloud.json"] = manifest({ apis = HTTP }), ["notes.md"] = "# notes",
			["data.json"] = "{}", ["old.lua"] = "return 1", ["public/a.txt"] = "a", ["other/x.txt"] = "x",
		}
		local app = node:unique("kept")
		spec.eq(node:deploy_package(app, make_targz(files), "application/gzip").status, 201)
		local kept = revisionFiles(node, app)
		for _, k in { "main.luau", "old.lua", "public/a.txt" } do
			spec.ok(kept[k], kept)
		end
		for _, k in { "notes.md", "data.json", "other/x.txt" } do
			spec.ok(not kept[k], kept)
		end
	end)

	spec.test("a revision over 8 MiB is refused", { story = STORY, ac = 4 }, function(t)
		-- ...one revision's kept files may weigh 8 MiB together; more is refused with `the bundle exceeds 8 MiB`.
		local node = t.node()
		local app = node:unique("eight")
		local r = node:deploy_package(
			app,
			make_targz({ ["main.luau"] = echo_app(), ["public/a.txt"] = string.rep("a", 5 * MiB), ["public/b.txt"] = string.rep("b", 4 * MiB) }),
			"application/gzip",
			""
		)
		spec.ok(r.status == 400 and spec.contains(r.error, "the bundle exceeds 8 MiB"), r)
		local good = node:deploy_package(
			node:unique("eight"),
			make_targz({ ["main.luau"] = echo_app(), ["public/a.txt"] = string.rep("a", 7 * MiB) }),
			"application/gzip"
		)
		spec.eq(good.status, 201, good)
	end)

	spec.test("a file that is not utf8 is left out and the command line says which", { story = STORY, ac = 4 }, function(t)
		-- A kept file that is not UTF-8 text is left out, and the command line says which.
		local node = t.node()
		local name = node:unique("binary")
		local d = write_tree(`{t:tmp()}/{name}`, {
			["main.luau"] = echo_app("ok"),
			["neocloud.json"] = manifest({ apis = HTTP }),
			["public/pic.png"] = "\137PNG\r\n\26\n\255\254\0\1",
		})
		local r = node:cli({ "deploy", d, "--grant-declared" })
		spec.eq(r.returncode, 0, r.stderr)
		spec.has(r.stdout .. r.stderr, "pic.png")
		spec.ok(not revisionFiles(node, name)["public/pic.png"])
	end)

	spec.test("the api lists the files it left out", { story = STORY, ac = 4 }, function(t)
		-- ...and a package deployed through the API answers with the files it left out (`skipped`).
		local node = t.node()
		local name = node:unique("binapi")
		local r = node:deploy_package(
			name,
			make_zip({ ["main.luau"] = echo_app("ok"), ["public/pic.png"] = "\137PNG\255\254\0" }),
			"application/zip"
		)
		spec.eq(r.status, 201, r)
		spec.eq(r.data.skipped, { "public/pic.png" }, r.data)
		spec.ok(not revisionFiles(node, name)["public/pic.png"])
	end)

	for _, ext in { "so", "dylib", "dll" } do
		spec.test(`a native library in a package is refused [{ext}]`, { story = STORY, ac = 5 }, function(t)
			-- A native library (`.so`, `.dylib`, `.dll`) in a package is refused with a message that an app's package carries
			-- none and that native modules wait for the app's `.app.ntar` (NEOC-768).
			local node = t.node()
			local files = { ["main.luau"] = echo_app(), [`native/hello.{ext}`] = "not really a library" }
			local r = node:deploy_package(node:unique("smuggle"), make_zip(files), "application/zip", "")
			spec.ok(r.status == 400 and spec.contains(r.error, "carries none"), r)
			local name = node:unique("smuggle")
			local d = write_tree(`{t:tmp()}/{name}`, { ["main.luau"] = echo_app(), [`lib.{ext}`] = "x" })
			local c = node:cli({ "deploy", d })
			spec.ok(c.returncode ~= 0 and spec.contains(c.stderr .. c.stdout, "carries none"), c)
		end)
	end

	spec.test("mcp sends files as json under the 8 MiB limit", { story = STORY, ac = 6 }, function(t)
		-- The CLI, the API and a catalog release accept all four forms under the same limits; MCP and the console editor
		-- send the app's files as JSON under the 8 MiB limit.
		local node = t.node()
		local app = node:unique("mcpjson")
		local out = node:mcp("deploy_app", { app = app, files = { ["main.luau"] = echo_app("via mcp") }, apis = HTTP, grant_declared = true })
		spec.ok(out.revision, out)
		spec.eq(node:app(app).data, "via mcp")
		local big = node:rpc("tools/call", {
			name = "deploy_app",
			arguments = {
				app = node:unique("mcpbig"),
				files = { ["main.luau"] = echo_app(), ["public/big.txt"] = string.rep("a", 9 * MiB) },
			},
		})
		local refused = big.status >= 400
		if type(big.data) == "table" then
			refused = refused or big.data.error ~= nil or (big.data.result ~= nil and big.data.result.isError == true)
		else
			refused = refused or spec.contains(tostring(big.data), "error")
		end
		spec.ok(refused, big)
		local r = node:deploy(node:unique("jsonbig"), { ["main.luau"] = echo_app(), ["public/big.txt"] = string.rep("a", 9 * MiB) })
		spec.ok(r.status == 400 and spec.contains(r.error, "8 MiB"), r)
	end)
end
