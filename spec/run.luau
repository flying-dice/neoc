--!nocheck
-- The executable requirements: Luau specs run by the pinned Lute (story 030, "Repository tooling is Luau"). See spec/README.md.
--
--   scripts/lute.sh run spec/run.luau <neoc|neocloud> [options] [filter...]
--
--   filter                    only tests whose `file::name` contains it (several: any of them)
--   --spec-report             print, per story and acceptance criterion, the tests that encode it and how they ended
--   --list                    print the selected tests and stop
--   --receipts FILE          write, after the verdict, { exit, complete, counts, tests = [{ id, outcome, seconds }] }; ids are
--                            `<suite>/<file>::<test name>`, outcome is passed, failed or skipped
--   --id ID | --ids-file F    run exactly those tests (ids as in the receipts); several allowed
--file NAME              load only the spec files whose name contains NAME (repeatable)
--   --target local|docker     what to run against (default local; SPEC_TARGET)
--   --image-tag TAG | --neoc-image REF | --neocloud-image REF | --native-builder-image REF     (docker target)
--
-- The suites drive the built binaries as a black box: NEOC_BIN / NEOCLOUD_BIN, else `cargo build -p neoc` (neocloud).
-- Exit status: 0 when every selected test passes or is skipped, 1 when one fails, 2 when the run cannot start (a bad
-- option, a test the requirements vault does not trace, a spec file not listed in its suite's index).

local process = require("@lute/process")
local proc = require("./harness/proc")
local spec = require("./harness/spec")
local target = require("./harness/target")

local USAGE =
	"usage: scripts/lute.sh run spec/run.luau <neoc|neocloud> [--spec-report] [--list] [--receipts FILE] [--id ID] [--file NAME] [--target local|docker] [--image-tag TAG] [--neoc-image REF] [--neocloud-image REF] [--native-builder-image REF] [filter...]"

local function main(): number
	local args = {}
	for i, a in process.args do
		if i > 1 then
			table.insert(args, a)
		end
	end
	local suites, filters = {}, {}
	local report, list = false, false
	local files: { string } = {}
	local ids: { string } = {}
	local receiptsPath: string? = nil
	local topts: { [string]: string } = {}
	local i = 1
	while i <= #args do
		local a = args[i]
		local function value(): string
			i += 1
			if args[i] == nil then
				print(`{a} needs a value\n{USAGE}`)
				process.exit(2)
			end
			return args[i]
		end
		if a == "--spec-report" then
			report = true
		elseif a == "--list" then
			list = true
		elseif a == "--file" then
			table.insert(files, value())
		elseif a == "--receipts" then
			receiptsPath = value()
		elseif a == "--id" then
			table.insert(ids, value())
		elseif a == "--ids-file" then
			local file = value()
			local found = 0
			for line in string.gmatch(proc.read(file) .. "\n", "([^\n]*)\n") do
				if line ~= "" then
					table.insert(ids, line)
					found += 1
				end
			end
			if found == 0 then
				print(`--ids-file {file} holds no test ids: refusing to run everything instead`)
				return 2
			end
		elseif a == "--target" then
			topts.target = value()
		elseif a == "--image-tag" then
			topts.tag = value()
		elseif a == "--neoc-image" then
			topts.neoc = value()
		elseif a == "--neocloud-image" then
			topts.neocloud = value()
		elseif a == "--native-builder-image" then
			topts.native = value()
		elseif string.sub(a, 1, 2) == "--" then
			print(`unknown option {a}\n{USAGE}`)
			return 2
		elseif (a == "neoc" or a == "neocloud") and #filters == 0 then
			table.insert(suites, a)
		else
			table.insert(filters, a)
		end
		i += 1
	end
	if #suites ~= 1 then
		print("name the suite to run: neoc or neocloud\n" .. USAGE)
		return 2
	end
	if topts.target ~= nil and topts.target ~= "local" and topts.target ~= "docker" then
		print("--target is local or docker\n" .. USAGE)
		return 2
	end
	target.configure(topts)
	-- the exact ids name their files: load only those
	if #files == 0 then
		local seen = {}
		for _, id in ids do
			local file = string.match(id, "^[^/]+/([^:]+)::")
			if file and not seen[file] then
				seen[file] = true
				table.insert(files, file)
			end
		end
	end
	if receiptsPath ~= nil then
		-- a stale record must never be read as this run's: remove a regular file there, and nothing else (never recursively)
		local quoted = proc.quote(receiptsPath)
		if proc.sh(`[ -L {quoted} ] || [ -d {quoted} ]`).code == 0 then
			print(`--receipts {receiptsPath} is a directory or a symlink: refusing to remove it, give a path for a file`)
			return 2
		end
		proc.run({ "rm", "-f", receiptsPath })
	end

	local suite = suites[1]
	local index = require(`./{suite}/index`)
	-- every spec file of the suite is listed in its index (a file left out would silently not run)
	local listed = {}
	for _, entry in index do
		listed[entry[1]] = true
	end
	local missing = {}
	for _, rel in proc.find(`{proc.spec}/{suite}`, ".luau") do
		local name = string.match(rel, "^(test_[%w_]+)%.luau$")
		if name and not listed[name] then
			table.insert(missing, rel)
		end
	end
	if #files > 0 then
		local any = false
		for _, entry in index do
			for _, f in files do
				if string.find(entry[1], f, 1, true) then
					any = true
				end
			end
		end
		if not any then
			print(`no spec file of {suite} matches --file {table.concat(files, ", ")}`)
			return 2
		end
	end
	if #missing > 0 then
		print(`spec files not listed in spec/{suite}/index.luau: {table.concat(missing, ", ")}`)
		return 2
	end
	for _, entry in index do
		local wanted = #files == 0
		for _, f in files do
			if string.find(entry[1], f, 1, true) then
				wanted = true
			end
		end
		if wanted then
			entry[2]()(spec.scope(entry[1]))
		end
	end
	require(`./{suite}/fixtures`)
	local code, results = spec.run({ filters = filters, ids = ids, report = report, list = list, label = suite })
	target.cleanup()
	-- the record: written only now, after the verdict, so its absence means the run did not finish
	if receiptsPath ~= nil and not list and code ~= 2 then
		local counts = { passed = 0, failed = 0, skipped = 0 }
		for _, r in results do
			counts[r.outcome] += 1
		end
		proc.write(
			receiptsPath,
			spec.json.serialize({
				suite = suite,
				target = if target.isDocker() then "docker" else "local",
				exit = code,
				complete = true,
				passed = counts.passed,
				failed = counts.failed,
				skipped = counts.skipped,
				tests = results,
			})
		)
	end
	proc.finish()
	return code
end

-- Lute can exit 0 after an uncaught error on the main thread: any error is a verdict of its own (exit 70)
local ok, result = xpcall(main, function(err)
	return tostring(err) .. "\n" .. debug.traceback("", 2)
end)
if not ok then
	print("spec run aborted:\n" .. tostring(result))
	pcall(target.cleanup)
	pcall(proc.finish)
	process.exit(70)
end
process.exit(result)
