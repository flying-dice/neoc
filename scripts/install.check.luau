-- Checks the macOS paths of scripts/install.sh with `uname`, `sysctl` and `curl` stubbed on PATH: no network, nothing
-- installed. An Intel Mac is refused before anything is downloaded; a shell under Rosetta on Apple silicon (uname says
-- x86_64, the hardware is arm64) selects aarch64-apple-darwin (decision 039).
--   scripts/lute.sh run scripts/install.check.luau

local process = require("@lute/process")
local tooling = require("./tooling")

local INSTALL = tooling.realpath(`{string.match(process.args[1], "^(.*)/[^/]*$") or "."}/install.sh`)

local failures = 0

local function check(ok: boolean, what: string)
	if ok then
		print(`ok: {what}`)
	else
		failures += 1
		tooling.eprint(`FAILED: {what}`)
	end
end

--- Runs install.sh on a Mac whose `uname -m` says x86_64 and whose `sysctl hw.optional.arm64` says `arm64hw`.
local function install(arm64hw: string): (tooling.Result, boolean)
	local dir = tooling.mktemp("w57-install-")
	local bin = `{dir}/bin`
	local curlLog = `{dir}/curl.log`
	tooling.writeFile(`{bin}/uname`, '#!/bin/sh\nif [ "$1" = -s ]; then echo Darwin; else echo x86_64; fi\n')
	tooling.writeFile(`{bin}/sysctl`, `#!/bin/sh\necho {arm64hw}\n`)
	tooling.writeFile(`{bin}/curl`, `#!/bin/sh\necho "$*" >> "{curlLog}"\nexit 22\n`)
	tooling.run({ "chmod", "+x", `{bin}/uname`, `{bin}/sysctl`, `{bin}/curl` })
	local run = tooling.run({ "bash", INSTALL }, {
		env = {
			PATH = `{bin}:{process.env.PATH or "/usr/bin:/bin"}`,
			NEOC_VERSION = "v0.0.0",
			NEOC_INSTALL_DIR = `{dir}/install`,
		},
	})
	local downloaded = tooling.exists(curlLog)
	tooling.rmrf(dir)
	return run, downloaded
end

local intel, intelDownloaded = install("0")
check(intel.exitcode == 1, "an Intel Mac exits 1")
check(tooling.contains(intel.stderr, "Intel Macs (x86_64 macOS) are not supported"), "an Intel Mac is told it is not supported")
check(not intelDownloaded, "an Intel Mac downloads nothing")
check(not tooling.contains(intel.stdout, "Installing"), "an Intel Mac starts no install")

local rosetta, rosettaDownloaded = install("1")
check(tooling.contains(rosetta.stdout, "for aarch64-apple-darwin"), "a Rosetta shell on Apple silicon selects aarch64-apple-darwin")
check(not tooling.contains(rosetta.stderr, "not supported"), "a Rosetta shell is not refused")
check(rosettaDownloaded, "a Rosetta shell reaches the (stubbed) download")

--- Runs install.sh on Linux x86_64 with `uname` and `curl` stubbed: the stub curl serves fake release assets (and the
--- SHA256SUMS that lists them) from a folder, and logs every URL it is asked for. `opts.piped` feeds the script to
--- `bash -s` on stdin, as `curl ... | bash -s -- ARGS` does; otherwise it runs as a file. `opts.wsl` sets
--- WSL_DISTRO_NAME. `opts.relay` makes the installer's parent a real Bash whose argv[0] is /init (`exec -a /init bash`),
--- as WSL's relay is; otherwise the parent is an ordinary Bash.
type Linux = { run: tooling.Result, urls: string, installed: { [string]: boolean } }
local function linux(args: { string }, opts: { piped: boolean?, wsl: boolean?, relay: boolean? }): Linux
	local dir = tooling.mktemp("w57-install-")
	local bin = `{dir}/bin`
	local assets = `{dir}/assets`
	local curlLog = `{dir}/curl.log`
	local target = "x86_64-unknown-linux-gnu"
	tooling.writeFile(`{bin}/uname`, '#!/bin/sh\nif [ "$1" = -s ]; then echo Linux; else echo x86_64; fi\n')
	tooling.writeFile(
		`{bin}/curl`,
		`#!/bin/sh\nout=''; url=''\nwhile [ $# -gt 0 ]; do case "$1" in -o) out="$2"; shift 2 ;; -*) shift ;; *) url="$1"; shift ;; esac; done\necho "$url" >> "{curlLog}"\ncp "{assets}/$(basename "$url")" "$out" || exit 22\n`
	)
	local sums = ""
	for _, name in { "neoc", "neocloud" } do
		local asset = `{assets}/{name}-{target}`
		tooling.writeFile(asset, `#!/bin/sh\necho "{name} 0.0.0"\n`)
		local digest = tooling.run({ "sha256sum", asset }).stdout
		sums ..= `{string.match(digest, "^(%x+)") or ""}  {name}-{target}\n`
	end
	tooling.writeFile(`{assets}/SHA256SUMS`, sums)
	tooling.run({ "chmod", "+x", `{bin}/uname`, `{bin}/curl` })

	local env = {
		PATH = `{bin}:{process.env.PATH or "/usr/bin:/bin"}`,
		NEOC_VERSION = "v0.0.0",
		NEOC_INSTALL_DIR = `{dir}/install`,
		WSL_DISTRO_NAME = if opts.wsl then "Ubuntu" else "",
	}
	-- the parent shell runs the pipeline (or the file), so the installer's $PPID is that shell
	local parentScript = if opts.piped then 'f="$1"; shift; cat "$f" | bash -s -- "$@"' else 'f="$1"; shift; bash "$f" "$@"'
	local argv = if opts.relay
		then { "bash", "-c", 'exec -a /init bash -c "$0" sh "$@"', parentScript, INSTALL }
		else { "bash", "-c", parentScript, "sh", INSTALL }
	for _, arg in args do
		table.insert(argv, arg)
	end
	local run = tooling.run(argv, { env = env })
	local installed = {}
	for _, name in { "neoc", "neocloud" } do
		installed[name] = tooling.exists(`{dir}/install/{name}`)
	end
	local urls = if tooling.exists(curlLog) then (tooling.read(curlLog) or "") else ""
	tooling.rmrf(dir)
	return { run = run, urls = urls, installed = installed }
end

local function installs(r: Linux, neoc: boolean, neocloud: boolean): boolean
	return r.run.exitcode == 0 and r.installed.neoc == neoc and r.installed.neocloud == neocloud
end

-- Package selection: neoc by default, one product when named, both only when both are named.
local default = linux({}, {})
check(installs(default, true, false), "no argument installs NeoC only")
check(not tooling.contains(default.urls, "neocloud-"), "no argument asks for no NeoCloud asset")
check(installs(linux({ "neoc" }, {}), true, false), "neoc installs NeoC only")
local cloud = linux({ "neocloud" }, {})
check(installs(cloud, false, true), "neocloud installs NeoCloud only")
check(not tooling.contains(cloud.urls, "/neoc-x86_64"), "neocloud asks for no NeoC asset")
check(installs(linux({ "neoc", "neocloud" }, {}), true, true), "neoc neocloud installs both")
local unknown = linux({ "nope" }, {})
check(unknown.run.exitcode == 1 and unknown.urls == "", "an unknown product is refused before any download")

-- The Windows relay boundary: only WSL + a piped script + a parent of exactly /init is refused.
local relay = linux({ "neocloud" }, { piped = true, wsl = true, relay = true })
check(relay.run.exitcode == 1, "a pipeline from Windows CMD into WSL exits 1")
check(tooling.contains(relay.run.stderr, "install.ps1") and tooling.contains(relay.run.stderr, "open a WSL shell"), "the refusal names PowerShell and WSL")
check(relay.urls == "" and not relay.installed.neoc and not relay.installed.neocloud, "the refusal requests and writes nothing")
check(installs(linux({}, { piped = true, wsl = true }), true, false), "the same pipeline from a WSL shell installs")
check(installs(linux({ "neocloud" }, { piped = true, relay = true }), false, true), "a piped script outside WSL installs")
check(installs(linux({}, { wsl = true, relay = true }), true, false), "a script file run in WSL installs, whatever its parent")

process.exit(if failures > 0 then 1 else 0)
