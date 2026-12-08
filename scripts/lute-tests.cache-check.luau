-- Acceptance check for scripts/lute.sh's cache (story 030): that concurrent first runs against an empty cache all
-- succeed (the install takes no lock; each installer works in a folder of its own and renames the verified binary into
-- place), that a modified binary in the cache is replaced without ever being run, whatever checksum file sits beside it,
-- and that an unwritable .tools fails at once with a message naming it.
--
--   scripts/lute.sh run scripts/lute-tests.cache-check.luau          (CI runs it after the "Pinned Lute" fetch)
--   LUTE_ARCHIVE=$(scripts/lute.sh --archive) scripts/lute.sh run scripts/lute-tests.cache-check.luau
--
-- Each check runs a copy of scripts/lute.sh in a throwaway repository layout under a temporary folder, so the real
-- .tools cache is never touched. Every install in it reads the pinned release zip from one local copy (scripts/lute.sh's
-- LUTE_ARCHIVE override), so the check makes no request however many installers it runs: with LUTE_ARCHIVE set (CI
-- passes the zip its cache restored) it downloads nothing at all; without it, the zip is downloaded once, before the
-- checked rounds, into the temporary folder. The launcher still checks that zip against the pinned zip digest and the
-- binary inside it against the pinned binary digest on every install, so both checks are exercised. Nothing but the
-- host's pinned release asset is ever fetched.
-- LUTE_CACHE_CHECK_ROUNDS (default 2) sets how many rounds of concurrent installers run; each round runs five.

local fs = require("@std/fs")
local process = require("@lute/process")
local task = require("@lute/task")
local tooling = require("./tooling")

local CONCURRENT = 5

local function main(): number
	local here = tooling.realpath(string.match(process.args[1], "^(.*)/[^/]*$") or ".")
	local rounds = tonumber(process.env.LUTE_CACHE_CHECK_ROUNDS or "") or 2
	local top = tooling.mktemp("lute-cache-check")
	local failures = 0

	local function cleanup()
		tooling.rmrf(top)
	end

	-- The one local copy of the pinned zip every installer below reads: the caller's, or one download made now.
	local archive = process.env.LUTE_ARCHIVE
	if archive == nil or archive == "" then
		tooling.run({ "mkdir", "-p", `{top}/download/scripts` })
		tooling.run({ "cp", `{here}/lute.sh`, `{top}/download/scripts/lute.sh` })
		local got = tooling.run({ "sh", `{top}/download/scripts/lute.sh`, "--archive" })
		if not got.ok then
			tooling.eprint("scripts/lute-tests.cache-check.luau: could not obtain the pinned Lute release zip")
			cleanup()
			return 1
		end
		archive = tooling.trim(got.stdout)
	end
	local env = { LUTE_ARCHIVE = archive :: string }

	local function check(name: string, ok: boolean)
		if ok then
			print(`ok    {name}`)
		else
			print(`FAIL  {name}`)
			failures += 1
		end
	end

	local function digest(path: string): string
		local sum = tooling.sh(`if command -v sha256sum >/dev/null 2>&1; then sha256sum "{path}"; else shasum -a 256 "{path}"; fi`)
		return string.match(sum.stdout, "^(%S+)") or ""
	end

	-- A repository layout holding only a copy of the launcher, so its .tools is this check's own.
	local function fresh(name: string): (string, string)
		local repo = `{top}/{name}`
		tooling.run({ "mkdir", "-p", `{repo}/scripts` })
		tooling.run({ "cp", `{here}/lute.sh`, `{repo}/scripts/lute.sh` })
		return repo, `{repo}/scripts/lute.sh`
	end

	local function readOr(path: string): string
		return tooling.read(path) or ""
	end

	-- An install that read the local zip says "unpacking"; one that downloaded says "fetching", which must never appear.
	local function installed(path: string): boolean
		return tooling.contains(readOr(path), "unpacking")
	end
	local function installedNothing(path: string): boolean
		local text = readOr(path)
		return not tooling.contains(text, "unpacking") and not tooling.contains(text, "fetching")
	end
	local function downloadedNothing(folder: string, count: number): boolean
		for i = 1, count do
			if tooling.contains(readOr(`{folder}/err.{i}`), "fetching") then
				return false
			end
		end
		return true
	end
	-- What the launches' stderr (err.1 .. err.N in a folder) must show: none downloaded, and at least one unpacked the local
	-- zip. Not every launch installs: one that starts after another has put the binary in the cache finds it, runs it, and
	-- says nothing, correctly, so how many install depends on timing. What does not depend on it is that the cache began
	-- empty, so the first launch to need the binary installs it, from the local zip; the count of launches that did is only
	-- ever at least one.
	local function installedSome(folder: string, count: number): boolean
		for i = 1, count do
			if installed(`{folder}/err.{i}`) and downloadedNothing(folder, count) then
				return true
			end
		end
		return false
	end
	local function noWorkFolderLeft(repo: string): boolean
		local ok, entries = pcall(fs.listDirectory, `{repo}/.tools`)
		if not ok then
			return true
		end
		for _, entry in entries do
			if tooling.startsWith(entry.name, ".lute-") then
				return false
			end
		end
		return true
	end

	-- ---- concurrent installers against an empty cache ----
	local last = ""
	for round = 1, rounds do
		local repo, launcher = fresh(`round-{round}`)
		last = repo
		local results: { tooling.Result } = {}
		local pending = CONCURRENT
		for i = 1, CONCURRENT do
			task.spawn(function()
				results[i] = tooling.run({ "sh", launcher, "--version" }, { env = env })
				pending -= 1
			end)
		end
		while pending > 0 do
			task.wait(0.05)
		end
		local bad = 0
		local printed = true
		local errors = {}
		for i = 1, CONCURRENT do
			tooling.writeFile(`{repo}/out.{i}`, results[i].stdout)
			tooling.writeFile(`{repo}/err.{i}`, results[i].stderr)
			if not results[i].ok then
				bad += 1
			end
			if results[i].stdout == "" then
				printed = false
			end
			table.insert(errors, results[i].stderr)
		end
		check(`round {round}: {CONCURRENT} concurrent first runs against an empty cache all succeed`, bad == 0)
		if bad ~= 0 then
			for _, text in errors do
				for _, line in tooling.lines(text) do
					print(`      | {line}`)
				end
			end
		end
		check(`round {round}: each of them ran Lute (printed its version)`, printed)
		check(`round {round}: at least one of them installed from the local zip, none downloaded`, installedSome(repo, CONCURRENT))
		-- Cached now: a further run installs nothing, so what was renamed into place is the pinned binary.
		local again = tooling.run({ "sh", launcher, "--version" }, { env = env })
		tooling.writeFile(`{repo}/again.err`, again.stderr)
		check(
			`round {round}: the binary left in the cache is the pinned one (a further run installs nothing)`,
			installedNothing(`{repo}/again.err`)
		)
		check(`round {round}: no installer left its work folder behind`, noWorkFolderLeft(repo))
	end

	-- ---- a worker delayed until the cache is populated passes ----
	-- The race this closes: a launch that starts after another has installed finds the binary and says nothing. Forced here
	-- rather than waited for: launch 1 runs to the end (it installs), and only then does launch 2 start, so it always finds
	-- a populated cache. The acceptance rule used for the concurrent rounds must pass them together (both succeeded, one
	-- installed, none downloaded), and must still refuse launches among which none installed.
	do
		local repo, launcher = fresh("delayed")
		local first = tooling.run({ "sh", launcher, "--version" }, { env = env })
		tooling.writeFile(`{repo}/out.1`, first.stdout)
		tooling.writeFile(`{repo}/err.1`, first.stderr)
		local second = tooling.run({ "sh", launcher, "--version" }, { env = env })
		tooling.writeFile(`{repo}/out.2`, second.stdout)
		tooling.writeFile(`{repo}/err.2`, second.stderr)
		check("a worker delayed until the cache is populated runs Lute and succeeds", first.exitcode + second.exitcode == 0)
		check("the delayed worker installed nothing", installedNothing(`{repo}/err.2`))
		check("launches of which the first installed and the delayed one did not are accepted", installedSome(repo, 2))
		tooling.run({ "mkdir", `{repo}/only-delayed` })
		tooling.writeFile(`{repo}/only-delayed/err.1`, readOr(`{repo}/err.2`))
		check("launches of which none installed are not accepted", not installedSome(`{repo}/only-delayed`, 1))
	end

	-- ---- a modified binary in the cache is replaced, never run ----
	if last ~= "" then
		local repo = last
		local launcher = `{repo}/scripts/lute.sh`
		-- The launcher's own answer, trusted only if it succeeded and names a file inside this check's temporary cache: an
		-- empty or foreign path would send the fixture below (and its .sha256) into the caller's working directory.
		local located = tooling.run({ "sh", launcher, "--path" }, { env = env })
		local bin = if located.ok then tooling.trim(located.stdout) else ""
		if tooling.contains(bin, "..") or not tooling.startsWith(bin, `{repo}/.tools/`) then
			bin = ""
		end
		if bin == "" or not tooling.isFile(bin) then
			print(`FAIL  the launcher gave no cached binary inside {repo}/.tools to modify, so the modified-binary check cannot run`)
			for _, line in tooling.lines(located.stderr) do
				print(`      | {line}`)
			end
			failures += 1
		else
			local marker = `{repo}/the-modified-binary-ran`
			tooling.run({ "rm", "-f", marker })
			tooling.writeFile(`{bin}.new`, `#!/bin/sh\necho ran >"{marker}"\necho "a modified binary"\n`)
			tooling.run({ "chmod", "+x", `{bin}.new` })
			tooling.run({ "mv", "-f", `{bin}.new`, bin })
			-- A checksum file beside it that agrees with the modified binary, as the layout before the pinned digests kept.
			tooling.writeFile(`{bin}.sha256`, `{digest(bin)}\n`)
			local fake = digest(bin)
			local swapped = tooling.run({ "sh", launcher, "--version" }, { env = env })
			tooling.writeFile(`{repo}/swap.err`, swapped.stderr)
			check("a modified cached binary, with a matching checksum file beside it, is replaced and Lute then runs", swapped.exitcode == 0)
			check("the modified binary was never run", not fs.exists(marker))
			check("the cached binary is no longer the modified one", digest(bin) ~= fake)
			check("the launcher's output is Lute's, not the modified binary's", not tooling.contains(swapped.stdout, "a modified binary"))
			check("the launcher installed the pinned binary again, from the local zip", installed(`{repo}/swap.err`))
			check("and downloaded nothing", not tooling.contains(readOr(`{repo}/swap.err`), "fetching"))
		end
	end

	-- ---- an unwritable .tools fails fast, naming it ----
	if tooling.trim(tooling.run({ "id", "-u" }).stdout) == "0" then
		print("skip  an unwritable .tools fails at once (running as root, which ignores permissions)")
	else
		local repo, launcher = fresh("unwritable")
		tooling.run({ "mkdir", `{repo}/.tools` })
		tooling.run({ "chmod", "555", `{repo}/.tools` })
		-- 1 is the launcher's own failure; a run that hung is ended by the watchdog's TERM (143).
		local ran = tooling.sh(
			'sh "$1" --version >"$2/out" 2>"$2/err" & pid=$!; (sleep 20; kill "$pid" 2>/dev/null) & watchdog=$!; '
				.. 'wait "$pid"; status=$?; kill "$watchdog" 2>/dev/null; wait "$watchdog" 2>/dev/null; exit "$status"',
			{ env = env }
		)
		-- positional parameters are not available through `sh -c <text>` here, so run it again in the form that takes them
		ran = tooling.run({
			"sh",
			"-c",
			'sh "$1" --version >"$2/out" 2>"$2/err" & pid=$!; (sleep 20; kill "$pid" 2>/dev/null) & watchdog=$!; '
				.. 'wait "$pid"; status=$?; kill "$watchdog" 2>/dev/null; wait "$watchdog" 2>/dev/null; exit "$status"',
			"check",
			launcher,
			repo,
		}, { env = env })
		check("an unwritable .tools ends the run at once, with exit 1", ran.exitcode == 1)
		check("and the message names the folder", tooling.contains(readOr(`{repo}/err`), `cannot write to {repo}/.tools`))
		tooling.run({ "chmod", "755", `{repo}/.tools` })
	end

	cleanup()
	if failures > 0 then
		print(`{failures} check(s) failed`)
		return 1
	end
	print("all checks pass")
	return 0
end

tooling.guard(main)
