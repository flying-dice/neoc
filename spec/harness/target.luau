--!nocheck
-- The target switch: run the suites against local builds (default) or against the Docker images.
--
-- `--target docker` (or SPEC_TARGET=docker) runs `neoc` with `docker run` and every NeoCloud node as a container of a
-- Docker Compose stack of its own (spec/harness/stack.luau). Images come from, in order:
--
--   --neoc-image / NEOC_IMAGE, --neocloud-image / NEOCLOUD_IMAGE   a reference to use as it is (pulled when missing)
--   --image-tag TAG                                                <namespace>/neoc:TAG and <namespace>/neocloud:TAG
--                                                                  (namespace: NEOC_IMAGE_NAMESPACE, default ghcr.io/flying-dice)
--   nothing given                                                  built from this working tree, tagged `spec-local`
--
-- Everything the run starts is registered here and removed at the end (spec.onExit), a killed run's compose projects at the
-- next start (`sweepDeadProjects`).

local json = require("@std/json")
local process = require("@lute/process")
local proc = require("./proc")

local M = {}

M.LOCAL_TAG = "spec-local"

local state = {
	target = process.env["SPEC_TARGET"] or "local",
	tag = process.env["SPEC_IMAGE_TAG"],
	neoc = process.env["NEOC_IMAGE"],
	neocloud = process.env["NEOCLOUD_IMAGE"],
	native = process.env["NEOC_NATIVE_BUILDER_IMAGE"],
	basetemp = nil,
}
local images: { [string]: string } = {}
local cleanups: { () -> () } = {}
local reaper: any = nil

--- Options the runner parsed: { target, tag, neoc, neocloud, native }.
function M.configure(o: { [string]: string? })
	state.target = o.target or state.target
	state.tag = o.tag or state.tag
	state.neoc = o.neoc or state.neoc
	state.neocloud = o.neocloud or state.neocloud
	state.native = o.native or state.native
end

function M.isDocker(): boolean
	return state.target == "docker"
end

--- The temp root mounted into every container at the same path, so host paths mean the same inside.
function M.basetemp(): string
	return state.basetemp or proc.scratch()
end

function M.setBasetemp(p: string)
	state.basetemp = proc.realpath(p)
end

local function docker(args: { string }, opts: any?): any
	local argv = { "docker" }
	for _, a in args do
		table.insert(argv, a)
	end
	return proc.run(argv, opts or { timeout = 1800 })
end
M.docker = docker

local function have(ref: string): boolean
	return docker({ "image", "inspect", ref }).code == 0
end

local function revision(): string
	local r = proc.run({ "git", "rev-parse", "HEAD" }, { cwd = proc.repo })
	local out = string.gsub(r.stdout, "%s+$", "")
	return if r.code == 0 and out ~= "" then out else "unknown"
end

--- The image reference for `neoc` or `neocloud`, built or pulled on first use.
function M.image(kind: string): string
	if images[kind] then
		return images[kind]
	end
	local given, tag = state[kind], state.tag
	local ref
	if given then
		ref = given
	elseif tag then
		ref = `{process.env["NEOC_IMAGE_NAMESPACE"] or "ghcr.io/flying-dice"}/{kind}:{tag}`
	else
		ref = `{kind}:{M.LOCAL_TAG}`
	end
	if not given and not tag then
		local dockerfile = if kind == "neoc" then "Dockerfile" else "crates/neocloud/Dockerfile"
		local r = docker({ "build", "-f", `{proc.repo}/{dockerfile}`, "--build-arg", `REVISION={revision()}`, "-t", ref, proc.repo })
		assert(r.code == 0, "docker build failed:\n" .. r.stderr)
	elseif not have(ref) then
		local r = docker({ "pull", ref })
		assert(r.code == 0, "docker pull failed:\n" .. r.stderr)
	end
	images[kind] = ref
	return ref
end

--- The `native-test` stage of the neoc Dockerfile (toolchain, sources, the fixture crate), always built from this tree.
function M.nativeBuilderImage(): string
	if images.native == nil and state.native then
		images.native = state.native
	end
	if images.native == nil then
		local ref = `neoc-native-builder:{M.LOCAL_TAG}`
		local r = docker({ "build", "--target", "native-test", "-f", `{proc.repo}/Dockerfile`, "-t", ref, proc.repo })
		assert(r.code == 0, "docker build failed:\n" .. r.stderr)
		images.native = ref
	end
	return images.native
end

--- Copy one file out of an image (never runs it).
function M.extractFromImage(ref: string, pathInImage: string, dest: string): string
	if proc.exists(dest) then
		return dest
	end
	proc.mkdirp(proc.join(dest, ".."))
	local created = docker({ "create", ref })
	assert(created.code == 0, created.stderr)
	local cid = string.gsub(created.stdout, "%s+$", "")
	docker({ "cp", `{cid}:{pathInImage}`, dest })
	docker({ "rm", "-f", cid })
	return dest
end

function M.registerCleanup(fn: () -> ())
	table.insert(cleanups, fn)
end

function M.cleanup()
	local todo = cleanups
	cleanups = {}
	for i = #todo, 1, -1 do
		pcall(todo[i])
	end
	if reaper ~= nil then
		pcall(proc.signal, reaper, "KILL")
		reaper = nil
	end
end

--- Lute cannot trap SIGINT or SIGTERM, so a run that is interrupted or crashes cannot tear its Compose projects down
--- itself. The first project registered starts a small watcher shell that waits for this process to die and then removes
--- every registered project (`down -v`) and the scratch folder; a run that ends normally kills it after its own cleanup.
function M.registerProject(name: string)
	local registry = proc.scratch() .. "/projects"
	-- the watcher first, in a process group of its own (a group-wide SIGTERM to the run must not take it too), then the project
	if reaper == nil then
		local script = `while kill -0 {proc.pid()} 2>/dev/null; do sleep 1; done; `
			.. `for p in $(cat {proc.quote(registry)} 2>/dev/null); do docker compose -p "$p" down -v --remove-orphans -t 2 >/dev/null 2>&1; done; `
			.. `rm -rf {proc.quote(proc.scratch())}`
		reaper = proc.spawn({ "/bin/sh", "-c", script }, { newGroup = true })
	end
	proc.sh(`echo {proc.quote(name)} >> {proc.quote(registry)}`)
end

--- Remove compose projects `spec-<pid>-<n>` left by a run that was killed (its pid no longer exists).
function M.sweepDeadProjects()
	local r = docker({ "compose", "ls", "-a", "--format", "json" })
	if r.code ~= 0 or string.gsub(r.stdout, "%s", "") == "" then
		return
	end
	local ok, projects = pcall(json.deserialize, r.stdout)
	if not ok then
		return
	end
	for _, p in projects do
		local pid = string.match(p.Name or "", "^spec%-(%d+)%-%d+$")
		if pid then
			local alive = proc.run({ "/bin/sh", "-c", `kill -0 {pid} 2>/dev/null` }).code == 0
			if not alive then
				docker({ "compose", "-p", p.Name, "down", "-v", "--remove-orphans", "-t", "1" })
			end
		end
	end
end

return M
