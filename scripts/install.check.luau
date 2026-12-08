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

process.exit(if failures > 0 then 1 else 0)
