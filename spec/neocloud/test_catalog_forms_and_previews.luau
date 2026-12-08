--!nocheck
-- Catalog halves of stories 004 and 006: a release accepts all four package forms under the same limits, and held and
-- prerelease releases are stored as previewable revisions.

local helpers = require("./helpers")

local HTTP_ONLY, app_archive, echo_text, release_of, view = helpers.HTTP_ONLY, helpers.app_archive, helpers.echo_text, helpers.release_of, helpers.view

local function concat(a, b)
	local out = table.clone(a)
	for _, v in b do
		table.insert(out, v)
	end
	return out
end

--- The body of a GitHub-shaped source on `hosts`, plus `kw`.
local function GH(hosts, kw)
	local body = { kind = "github", url = hosts.gh_origin, token = hosts.GH_TOKEN, location = "acme/apps" }
	for k, v in kw or {} do
		body[k] = v
	end
	return body
end

local function adopt(spec, node, hosts, app, pattern, kw)
	local body = GH(hosts, kw)
	body.asset = pattern
	local r = node:put(`/api/apps/{app}/source`, body)
	spec.eq(r.status, 200, r)
	return r.data
end

return function(spec)
	for _, case in { { "tar.gz", "form-{v}.tar.gz" }, { "zip", "form-{v}.zip" }, { "bundle", "form-{v}.luau" } } do
		local kind, asset = case[1], case[2]
		spec.test(`a catalog release accepts a tarball a zip and a bundle [{kind}]`, { story = { "neocloud", "004" }, ac = 6 }, function(t)
			-- The CLI, the API and a catalog release accept all four forms under the same limits (the folder form is the CLI's;
			-- a release asset is a .tar.gz, a .zip or a bundle file).
			local source_node, hosts = t.source_node(), t.hosts()
			hosts:publish("v1.0.0", { [spec.replace(asset, "{v}", "1.0.0")] = app_archive("v1.0.0", { kind = kind }) })
			local app = source_node:unique("form-" .. string.gsub(kind, "%.", ""))
			local v = adopt(spec, source_node, hosts, app, "form-*")
			spec.eq(release_of(v, "v1.0.0").status, "needs-approval", v)
			spec.eq(source_node:post(`/api/apps/{app}/source/releases/v1.0.0/accept`).status, 201)
			local got = source_node:wait_app(app, function(r)
				return r.status == 200
			end)
			spec.ok(got ~= nil and got.text == "v1.0.0")
			spec.eq(release_of(view(source_node, app), "v1.0.0").version, "1.0.0")
		end)
	end

	spec.test("an archive with one top directory deploys", { story = { "neocloud", "004" }, ac = 6 }, function(t)
		-- ...(a release archive may hold the app in one top directory).
		local source_node, hosts = t.source_node(), t.hosts()
		hosts:publish("v1.0.0", { ["nest-1.0.0.tar.gz"] = app_archive("v1.0.0", { nested = "the-app" }) })
		local app = source_node:unique("nested")
		adopt(spec, source_node, hosts, app, "nest-*")
		spec.eq(source_node:post(`/api/apps/{app}/source/releases/v1.0.0/accept`).status, 201)
		local got = source_node:wait_app(app, function(r)
			return r.status == 200
		end)
		spec.ok(got ~= nil and got.text == "v1.0.0")
	end)

	spec.test("a release is under the same limits", { story = { "neocloud", "004" }, ac = 6 }, function(t)
		-- ...under the same limits: a native library or an over-limit revision in a release is a failed release.
		local source_node, hosts = t.source_node(), t.hosts()
		hosts:publish("v1.0.0", {
			["native-1.0.0.tar.gz"] = app_archive("v1.0.0", { extra = { ["lib.so"] = "not for an app to carry" } }),
			["big-1.0.0.tar.gz"] = helpers.make_targz({
				["main.luau"] = echo_text("x"),
				["neocloud.json"] = helpers.manifest({ apis = HTTP_ONLY }),
				["public/a.txt"] = string.rep("a", 5 * 1024 * 1024),
				["public/b.txt"] = string.rep("b", 4 * 1024 * 1024),
			}),
		})
		local n = adopt(spec, source_node, hosts, source_node:unique("smuggle"), "native-*")
		local r = release_of(n, "v1.0.0")
		spec.ok(r.status == "failed" and spec.contains(r.error, "installed by the node operator"), spec.show(r))
		local b = adopt(spec, source_node, hosts, source_node:unique("big"), "big-*")
		r = release_of(b, "v1.0.0")
		spec.ok(r.status == "failed" and spec.contains(r.error, "8 MiB"), spec.show(r))
	end)

	spec.test("newer prereleases appear as previews when auto deploy is on", { story = { "neocloud", "006" }, ac = 3 }, function(t)
		-- Newer prereleases from the catalog appear as previews when auto-deploy is on.
		local source_node, hosts = t.source_node(), t.hosts()
		hosts:publish("v1.0.0", { ["pre-1.0.0.tar.gz"] = app_archive("v1.0.0") })
		local app = source_node:unique("pre")
		adopt(spec, source_node, hosts, app, "pre-*")
		source_node:post(`/api/apps/{app}/source/releases/v1.0.0/accept`)
		hosts:publish("v1.1.0-beta.1", { ["pre-1.1.0-beta.1.tar.gz"] = app_archive("v1.1.0-beta.1") }, true)
		source_node:post(`/api/apps/{app}/source/sync`)
		local r = release_of(view(source_node, app), "v1.1.0-beta.1")
		spec.ok(r.status == "preview" and source_node:app(`{app}@{r.revision}`).text == "v1.1.0-beta.1", spec.show(r))
		spec.eq(view(source_node, app).live, "v1.0.0")
		local off = source_node:unique("prenone")
		adopt(spec, source_node, hosts, off, "pre-*", { previews = false })
		source_node:post(`/api/apps/{off}/source/releases/v1.0.0/accept`)
		source_node:post(`/api/apps/{off}/source/sync`)
		spec.ne(release_of(view(source_node, off), "v1.1.0-beta.1").status, "preview", "previews can be turned off")
	end)

	spec.test("a held release is stored as a revision and can be previewed before it is accepted", { story = { "neocloud", "006" }, ac = 4 }, function(t)
		-- A held release is stored as a revision and can be previewed before it is accepted.
		local source_node, hosts = t.source_node(), t.hosts()
		hosts:publish("v1.0.0", { ["hold-1.0.0.tar.gz"] = app_archive("v1.0.0") })
		local app = source_node:unique("hold")
		adopt(spec, source_node, hosts, app, "hold-*")
		source_node:post(`/api/apps/{app}/source/releases/v1.0.0/accept`)
		hosts:publish("v1.1.0", { ["hold-1.1.0.tar.gz"] = app_archive("v1.1.0", { apis = concat(HTTP_ONLY, { "@neoc/json" }) }) })
		source_node:post(`/api/apps/{app}/source/sync`)
		local r = release_of(view(source_node, app), "v1.1.0")
		spec.ok(r.status == "needs-approval" and r.revision ~= nil, spec.show(r))
		local revs = {}
		for _, x in source_node:get(`/api/apps/{app}/deployments`).data.revisions do
			table.insert(revs, x.id)
		end
		spec.has(revs, r.revision)
		spec.eq(source_node:app(app).text, "v1.0.0")
		-- previewed before acceptance (its declared module is not granted, but neocloud:http is, so it serves)
		spec.eq(source_node:app(`{app}@{r.revision}`).text, "v1.1.0")
	end)
end
