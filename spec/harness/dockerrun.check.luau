--!nocheck
-- Check of the Docker wrapper script (dockerrun.writeWrapper) against a fake `docker`, so no container starts:
--
--   scripts/lute.sh run spec/harness/dockerrun.check.luau
--
-- Both shapes (exec, and the URL-rewriting pipeline that cannot exec) must pass stdin on, keep the exit status, rewrite
-- arguments and output, and leave no temporary folder behind. Exit status 0 when all hold, 1 otherwise.

local process = require("@lute/process")
local dockerrun = require("./dockerrun")
local proc = require("./proc")

local failures = 0
local function check(cond: boolean, what: string, detail: any?)
	if not cond then
		failures += 1
		print(`FAIL {what}` .. (if detail then `: {detail}` else ""))
	else
		print(`ok   {what}`)
	end
end

local function main()
	local dir = proc.scratch() .. "/dockercheck"
	local tmpdir = dir .. "/tmp"
	proc.mkdirp(dir .. "/bin")
	proc.mkdirp(tmpdir)
	-- the fake docker: prints its arguments, then the stdin it got, then an address on stderr; exits 7
	proc.write(
		dir .. "/bin/docker",
		'#!/bin/sh\necho "args: $*"\nprintf "stdin: "; cat\necho "err: http://n1:8080" >&2\nexit 7\n',
		"755"
	)
	local env = proc.getenv("PATH") :: string
	local runEnv = { PATH = `{dir}/bin:{env}`, TMPDIR = tmpdir, HOME = proc.getenv("HOME") or "/tmp", NEOCLOUD_URL = "http://127.0.0.1:99/a" }

	for _, shape in { "exec", "rewrite" } do
		local wrapper = dir .. "/wrapper-" .. shape
		local rewrite = if shape == "rewrite" then { ["http://127.0.0.1:99"] = "http://n1:8080" } else nil
		dockerrun.writeWrapper(wrapper, "img:1", "/mnt", "net1", rewrite, "/tmp")
		local r = proc.run({ wrapper, "secret", "set", "http://127.0.0.1:99/x" }, { env = runEnv, stdin = "s3cret-value\n" })
		check(r.code == 7, `{shape}: the exit status is docker's`, r.code)
		check(string.find(r.stdout, "stdin: s3cret-value", 1, true) ~= nil, `{shape}: stdin reaches docker`, r.stdout)
		check(string.find(r.stdout, "img:1 secret set", 1, true) ~= nil, `{shape}: the image and arguments follow the flags`, r.stdout)
		if shape == "rewrite" then
			check(string.find(r.stdout, "http://127.0.0.1:99/x", 1, true) ~= nil, "rewrite: output is mapped back to the caller's address", r.stdout)
			check(string.find(r.stderr, "http://127.0.0.1:99", 1, true) ~= nil and string.find(r.stderr, "n1:8080", 1, true) == nil, "rewrite: stderr is mapped back", r.stderr)
		end
		check(#proc.list(tmpdir) == 0, `{shape}: no temporary folder is left`, #proc.list(tmpdir))
	end
end

local ok, err = pcall(main)
proc.finish()
if not ok then
	print("check aborted: " .. tostring(err))
	process.exit(1)
end
process.exit(if failures == 0 then 0 else 1)
