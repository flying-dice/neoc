--!nocheck
-- Check of the runner's own safety rules (spec/run.luau), without starting a test:
--
--   scripts/lute.sh run spec/run.check.luau
--
-- --receipts never removes a directory or a symlink (exit 2, the folder and its files stay), and an --ids-file with no ids
-- exits 2 instead of running everything. Exit status 0 when all hold, 1 otherwise.

local process = require("@lute/process")
local proc = require("./harness/proc")

local failures = 0
local function check(cond: boolean, what: string, detail: any?)
	if not cond then
		failures += 1
		print(`FAIL {what}` .. (if detail then `: {detail}` else ""))
	else
		print(`ok   {what}`)
	end
end

local lute = process.execPath()
local function run(args: { string })
	local argv = { lute, "run", proc.spec .. "/run.luau", "neoc" }
	for _, a in args do
		table.insert(argv, a)
	end
	return proc.run(argv, { timeout = 120 })
end

local function main()
	local dir = proc.scratch() .. "/runcheck"
	proc.mkdirp(dir .. "/folder")
	proc.write(dir .. "/folder/keep.txt", "precious")

	local r = run({ "--receipts", dir .. "/folder", "--list" })
	check(r.code == 2, "a receipts path that is a directory is refused (exit 2)", r.code)
	check(proc.read(dir .. "/folder/keep.txt") == "precious", "the directory and its files are untouched")

	proc.sh(`ln -s {proc.quote(dir .. "/folder")} {proc.quote(dir .. "/link")}`)
	r = run({ "--receipts", dir .. "/link", "--list" })
	check(r.code == 2, "a receipts path that is a symlink is refused (exit 2)", r.code)
	check(proc.read(dir .. "/folder/keep.txt") == "precious", "the symlink's target is untouched")

	proc.write(dir .. "/stale.json", "{}")
	r = run({ "--receipts", dir .. "/stale.json", "--list" })
	check(r.code == 0 and not proc.exists(dir .. "/stale.json"), "a regular file there is removed as a stale record", r.code)

	proc.write(dir .. "/empty.ids", "\n\n")
	r = run({ "--ids-file", dir .. "/empty.ids", "--list" })
	check(r.code == 2 and string.find(r.stdout, "no test ids", 1, true) ~= nil, "an --ids-file with no ids exits 2, not the whole suite", r.stdout)
end

local ok, err = pcall(main)
proc.finish()
if not ok then
	print("check aborted: " .. tostring(err))
	process.exit(1)
end
process.exit(if failures == 0 then 0 else 1)
