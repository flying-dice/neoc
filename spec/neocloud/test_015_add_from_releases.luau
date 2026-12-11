--!nocheck
-- Story 015: Add an app from releases (the API behind the Projects screen's "Add from releases").

local helpers = require("./helpers")
local target = require("../harness/target")
local proc = require("../harness/proc")
local json = require("@std/json")

local STORY = { "neocloud", "015" }
local HTTP_ONLY, app_archive, release_of, view = helpers.HTTP_ONLY, helpers.app_archive, helpers.release_of, helpers.view

--- `dict({...}, **kw)`: the base fields with the given ones laid over them.
local function with(base: any, kw: any?): any
	for k, v in kw or {} do
		base[k] = v
	end
	return base
end

local function GH(hosts: any, kw: any?): any
	return with({ kind = "github", url = hosts.gh_origin, token = hosts.GH_TOKEN }, kw)
end

local function GL(hosts: any, kw: any?): any
	return with({ kind = "gitlab", url = hosts.gl_origin, token = hosts.GL_TOKEN }, kw)
end

local function put(node: any, app: string, body: any): any
	return node:put(`/api/apps/{app}/source`, body)
end

--- The `one_release` fixture: a fresh FakeHosts with one release carrying two assets.
local function one_release(t: any): any
	local h = t.hosts()
	if #h.releases == 0 then
		h:publish("v1.0.0", { ["alpha-1.0.0.tar.gz"] = app_archive("v1.0.0"), ["beta-1.0.0.tar.gz"] = app_archive("v1.0.0") })
	end
	return h
end

--- `str(x)`: the text of a value, to search it for a secret.
local function str(x: any): string
	return if type(x) == "string" then x else json.serialize(x)
end

return function(spec)
	spec.test("an app is added from GitHub or GitLab with host, repository, token, pattern and switch", { story = STORY, ac = 1 }, function(t)
		-- Projects offers Add from releases: an app name, GitHub or GitLab, a host, the repository or its URL, an optional token,
		-- an asset pattern and an auto-deploy switch (the API takes each).
		local source_node = t.source_node()
		local h = one_release(t)
		local kinds = source_node:get("/api/sources").data.kinds
		local names = {}
		for _, k in kinds do
			table.insert(names, k.kind)
		end
		spec.eq(names, { "github", "gitlab" })
		local a = source_node:unique("gh")
		local r = put(source_node, a, GH(h, { location = "acme/apps", asset = "alpha-*.tar.gz", auto_deploy = false }))
		spec.ok(r.status == 200 and r.data.kind == "github" and r.data.auto_deploy == false, r)
		local b = source_node:unique("ghurl")
		r = put(source_node, b, GH(h, { location = `{h.gh_origin}/acme/apps/releases`, asset = "alpha-*.tar.gz" }))
		spec.ok(r.status == 200 and spec.endswith(r.data.location, "acme/apps"), r.data)
		local c = source_node:unique("gl")
		r = put(source_node, c, GL(h, { location = "team/apps", asset = "alpha-*.tar.gz" }))
		spec.ok(r.status == 200 and r.data.kind == "gitlab" and r.data.who == "signed in as root", r.data)
	end)

	spec.test("the host, repository and token are checked before anything is stored", { story = STORY, ac = 2 }, function(t)
		-- The host, repository and token are checked before anything is stored; a failure says which of them is wrong.
		local source_node = t.source_node()
		local h = one_release(t)
		local a = source_node:unique("bad")
		local wrong = put(source_node, a, GH(h, { token = "nope", location = "acme/apps" }))
		spec.ok(wrong.status == 400 and spec.contains(wrong.error, "refused the token"), wrong)
		spec.eq(source_node:get(`/api/apps/{a}/source`).status, 404, "nothing stored")
		local nowhere = put(source_node, a, GH(h, { location = "acme/secret" }))
		spec.ok(nowhere.status == 400 and nowhere.error ~= "", nowhere)
		spec.eq(source_node:get(`/api/apps/{a}/source`).status, 404)
		local unreachable = put(source_node, a, { kind = "github", url = "http://127.0.0.1:9", token = "x", location = "acme/apps" })
		spec.ok(unreachable.status == 400 and unreachable.error ~= "", unreachable)
		spec.eq(source_node:get(`/api/apps/{a}/source`).status, 404)
		spec.hasnt(wrong.text .. nowhere.text, "gh-token")
	end)

	spec.test("the token is never shown again and goes only to its own host", { story = STORY, ac = 3 }, function(t)
		-- The token is stored encrypted, is never shown again and is sent only to its own host (a release asset on another host
		-- downloads without it).
		local source_node = t.source_node()
		local h = one_release(t)
		local a = source_node:unique("tok")
		local r = put(source_node, a, GL(h, { location = "team/apps", asset = "mirror.tar.gz" }))
		spec.ok(r.status == 200 and r.data.token == true, r)
		source_node:post(`/api/apps/{a}/source/releases/v1.0.0/accept`)
		local shown = { view(source_node, a), source_node:get("/api/projects").data, source_node:mcp("catalog_app", { app = a }) }
		for _, x in shown do
			spec.hasnt(str(x), h.GL_TOKEN)
		end
		spec.eq(source_node:get(`/api/apps/{a}/source`).data.live, "v1.0.0", "the mirror asset on another host downloads")
		spec.eq(#h.leaks, 0, "a token reached the storage host: " .. table.concat(h.leaks, ", "))
	end)

	spec.test("the token is encrypted even without a cluster key on a single node", { story = STORY, ac = 3 }, function(t)
		-- ...the token is stored encrypted (a single node with no cluster key makes one, as for secrets).
		if target.isDocker() then
			t:skip("docker target: the stack's nodes share a Postgres, so they are a cluster and must be given a key")
		end
		spec.eq(t.fresh_node("spec-autokey-token"):get("/api/platform").data.security.secrets_encrypted, true)
	end)

	spec.test("with a cluster key secrets and tokens are encrypted", { story = STORY, ac = 3 }, function(t)
		-- ...stored encrypted: a node with a cluster key reports it.
		local n = t.fresh_node("spec-keyed", { args = { "--cluster-key", "spec-cluster-key-0123456789" } })
		spec.eq(n:get("/api/platform").data.security.secrets_encrypted, true)
	end)

	spec.test("several apps come from one repository by asset pattern", { story = STORY, ac = 4 }, function(t)
		-- Several apps can come from one repository by giving each its own asset pattern.
		local source_node = t.source_node()
		local h = one_release(t)
		local a, b = source_node:unique("alpha"), source_node:unique("beta")
		spec.eq(put(source_node, a, GH(h, { location = "acme/apps", asset = "alpha-*.tar.gz" })).status, 200)
		spec.eq(put(source_node, b, GH(h, { location = "acme/apps", asset = "beta-*.tar.gz" })).status, 200)
		for _, app in { a, b } do
			local status = release_of(view(source_node, app), "v1.0.0").status
			spec.ok(status == "deployed" or status == "needs-approval", status)
		end
		spec.eq(release_of(view(source_node, a), "v1.0.0").asset, "alpha-1.0.0.tar.gz")
		spec.eq(release_of(view(source_node, b), "v1.0.0").asset, "beta-1.0.0.tar.gz")
		local c = source_node:unique("nopattern")
		local v = put(source_node, c, GH(h, { location = "acme/apps" })).data
		spec.ok(spec.contains(release_of(v, "v1.0.0").error, "2 assets match") and release_of(v, "v1.0.0").status == "no-asset", v)
	end)

	spec.test("no platform-wide source or account is required or offered", { story = STORY, ac = 5 }, function(t)
		-- No platform-wide source or account is required or offered.
		local source_node = t.source_node()
		spec.eq(source_node:get("/api/connections").status, 404)
		spec.eq(source_node:get("/api/platform").status, 200)
		local out = string.lower(proc.run({ source_node.binary, "serve", "--help" }).stdout)
		spec.ok(not spec.contains(out, "github") and not spec.contains(out, "gitlab"), out)
	end)

	spec.test("an app added from releases is a draft until a release is live", { story = STORY, ac = 6 }, function(t)
		-- An app added from releases is a draft, not served, until a release is live; a first release that declares modules waits
		-- for approval.
		local source_node = t.source_node()
		local h = one_release(t)
		local a = source_node:unique("draft")
		local v = put(source_node, a, GH(h, { location = "acme/apps", asset = "alpha-*.tar.gz" })).data
		spec.eq(v.live, nil)
		local r = release_of(v, "v1.0.0")
		spec.ok(r.status == "needs-approval" and r.needs_approval == true and spec.same(r.extra, HTTP_ONLY), r)
		spec.ne(source_node:app(a).status, 200)
		local project = nil
		for _, p in source_node:get("/api/projects").data.projects do
			if p.name == a then
				project = project or p
			end
		end
		spec.ok(project ~= nil, "the project is listed")
		spec.ok(project.revision == nil and project.source.needs_approval == "v1.0.0", project)
		spec.eq(source_node:grants(a).granted, {}, "nothing is granted before a person accepts")
		spec.eq(source_node:post(`/api/apps/{a}/source/releases/v1.0.0/accept`).status, 201)
		spec.eq(source_node:wait_app(a, function(x)
			return x.status == 200
		end).text, "v1.0.0")
	end)

	spec.test("an explicitly selected sealed release keeps its binary assets through preview, approval and restart", { story = STORY, ac = 7 }, function(t)
		local node = t.fresh_node("spec-sealed-release")
		local h = t.hosts()
		local platform = node:get("/api/platform").data.target
		local other = if platform == "linux_arm64" then "linux_x64" else "linux_arm64"
		local tag = "v1.0.0"
		local dir = t:tmp()
		local neoc = t.neoc_bin()
		local versionOutput = proc.run({ neoc, "--version" }, { cwd = dir })
		spec.eq(versionOutput.code, 0, versionOutput.stderr)
		local version = assert(string.match(versionOutput.stdout, "^neoc%s+(%S+)"), versionOutput.stdout)
		local png = "\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x04\x00\x00\x00\xb5\x1c\x0c\x02"
			.. "\x00\x00\x00\x0bIDAT\x78\x9c\x63\xf8\xff\x1f\x00\x03\x00\x01\xff\xfc\x25\xdcQ\x00\x00\x00\x00IEND\xae\x42\x60\x82"
		proc.write(dir .. "/loom.config.luau", 'return {package={name="catalog-sealed", version="1.0.0"}, neoc={runtime="' .. version .. '",entry="main.luau"}}')
		proc.write(dir .. "/main.luau", "return nil\n")
		proc.write(dir .. "/neocloud.json", '{"name":"Sealed Release","description":"A binary asset","apis":["@neocloud/http"]}')
		proc.mkdirp(dir .. "/public")
		proc.write(dir .. "/public/index.html", '<img src="./logo.png" alt="Release artwork">')
		proc.write(dir .. "/public/logo.png", png)
		local function seal(buildTarget: string, gzip: boolean): (string, string)
			local cmd = { neoc, "build", "--target", buildTarget }
			if gzip then
				table.insert(cmd, "--gzip")
			end
			local build = proc.run(cmd, { cwd = dir })
			spec.eq(build.code, 0, build.stderr)
			local name = `catalog-sealed-1.0.0-{buildTarget}.app.ntar` .. (if gzip then ".gz" else "")
			return name, proc.read(dir .. "/dist/" .. name)
		end
		local asset, tar = seal(platform, false)
		local gzAsset, gz = seal(platform, true)
		local wrongAsset, wrongTar = seal(other, false)
		h:publish(tag, { [asset] = tar, [gzAsset] = gz, [wrongAsset] = wrongTar, ["ordinary.tar.gz"] = app_archive(tag) })

		local function add(app: string, pattern: string?, auto: boolean): any
			local r = put(node, app, GH(h, { location = "acme/apps", asset = pattern, auto_deploy = auto }))
			spec.eq(r.status, 200, r.text)
			return release_of(r.data, tag)
		end
		local function action(app: string, verb: string): any
			return node:post(`/api/apps/{app}/source/releases/{tag}/{verb}`)
		end
		local function assertPng(app: string)
			local html = node:app(app)
			spec.ok(html.status == 200 and spec.contains(html.text, './logo.png'), html)
			local picture = node:app(app, "/logo.png")
			spec.eq(picture.status, 200, picture.text)
			spec.eq(picture.headers["content-type"], "image/png")
			spec.eq(picture.text, png, "the same-origin PNG matches the release bytes")
		end

		spec.eq(add("ordinary", nil, false).asset, "ordinary.tar.gz")
		local app = "sealed"
		spec.eq(add(app, `*-{platform}.app.ntar`, false).asset, asset)
		spec.ne(node:app(app).status, 200, "a new release project is a draft")
		local preview = action(app, "preview")
		spec.eq(preview.status, 201, preview.text)
		local revision = preview.data.revision
		spec.eq(preview.data.live, false)
		spec.eq(node:grants(app).granted, {})
		spec.ne(node:app(app).status, 200)
		assertPng(`{app}@{revision}`)
		local deployment = node:get(`/api/apps/{app}/deployments/{revision}`).data
		spec.eq(deployment.artifact.size, #tar)
		local downloaded = h.downloads
		local held = action(app, "deploy")
		spec.eq(held.status, 202, held.text)
		spec.eq(held.data.revision, revision)
		spec.eq(held.data.extra, HTTP_ONLY)
		spec.eq(held.data.manifest.name, "Sealed Release")
		spec.eq(node:grants(app).granted, {})
		spec.ne(node:app(app).status, 200)
		node:restart()
		assertPng(`{app}@{revision}`)
		spec.eq(release_of(view(node, app), tag).status, "needs-approval")
		spec.eq(node:grants(app).granted, {})
		local accepted = action(app, "accept")
		spec.eq(accepted.status, 201, accepted.text)
		spec.eq(accepted.data.revision, revision)
		spec.eq(accepted.data.reused, true)
		spec.eq(h.downloads, downloaded, "deploy and acceptance reused the persisted bytes")
		spec.eq(node:grants(app).granted, HTTP_ONLY)
		assertPng(app)
		node:restart()
		assertPng(app)
		spec.eq(node:grants(app).granted, HTTP_ONLY)

		local zipped = add("sealed-gzip", gzAsset, true)
		spec.eq(zipped.status, "needs-approval")
		spec.eq(node:grants("sealed-gzip").granted, {})
		spec.ne(node:app("sealed-gzip").status, 200)
		local zippedDeployment = node:get(`/api/apps/sealed-gzip/deployments/{zipped.revision}`).data
		spec.eq(zippedDeployment.artifact, deployment.artifact, "compression does not change the canonical artifact")
		spec.eq(action("sealed-gzip", "accept").status, 201)
		assertPng("sealed-gzip")

		add("sealed-first-accept", asset, false)
		spec.eq(node:grants("sealed-first-accept").granted, {})
		local first = action("sealed-first-accept", "accept")
		spec.eq(first.status, 201, first.text)
		spec.eq(first.data.live, true)
		spec.eq(node:grants("sealed-first-accept").granted, HTTP_ONLY)
		assertPng("sealed-first-accept")

		spec.eq(add("wrong-target", wrongAsset, false).asset, wrongAsset)
		local wrong = action("wrong-target", "accept")
		spec.ok(wrong.status == 400 and spec.contains(wrong.error, `this is a {other} app`), wrong)
		spec.eq(node:grants("wrong-target").granted, {})
		spec.ne(node:app("wrong-target").status, 200)

		local generic = "mislabelled"
		h:publish("v2.0.0", { ["generic.tar.gz"] = gz })
		add(generic, nil, false)
		local refused = node:post(`/api/apps/{generic}/source/releases/v2.0.0/accept`)
		spec.ok(refused.status == 400 and spec.contains(refused.error, "select the sealed release's .app.ntar"), refused)
		spec.eq(node:grants(generic).granted, {})
		spec.ne(node:app(generic).status, 200)
	end)
end
