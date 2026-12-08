-- The pre-PR gate for the Rust workspace (neoc, its runtime crates and NeoCloud): it needs Rust, cargo-deny and
-- luau-lsp (the pinned version, on PATH). Every step must pass exactly as written; the first failure stops the run.
--
--   scripts/lute.sh run scripts/check-neoc.luau
--
-- It is fast on purpose (iteration speed is a requirement): what takes minutes is not here but in
-- scripts/check-slow.luau.
--
-- NEOC_REQUIRE_LUAU_LSP=1 is set here: a missing luau-lsp fails the strict-mode check of the VM's test scripts
-- (tooling/neoc-types/tests/strict_luau.rs) instead of skipping it.

local process = require("@lute/process")
local tooling = require("./tooling")

local function main(): number
	local root = tooling.realpath(`{string.match(process.args[1], "^(.*)/[^/]*$") or "."}/..`)
	local env = { NEOC_REQUIRE_LUAU_LSP = "1" }

	--- Prints the step's heading and runs its command in the repository root; its status when it fails.
	local function step(heading: string, argv: { string }): number
		print(`\n==> {heading}`)
		local result = tooling.run(argv, { cwd = root, env = env, stdio = "inherit" })
		return result.exitcode
	end

	local steps: { { heading: string, argv: { string } } } = {
		{ heading = "cargo fmt --check", argv = { "cargo", "fmt", "--check" } },
		{
			heading = "cargo clippy --workspace --all-targets -- -D warnings",
			argv = { "cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings" },
		},
		-- `neoc-*` is the runtime: neoc-vm, neoc-vm-core, neoc-vm-std and the neoc-vm-lib-* module crates.
		{ heading = "cargo test -p neoc -p 'neoc-*'", argv = { "cargo", "test", "-p", "neoc", "-p", "neoc-*" } },
		-- No test reaches the internet (the @neoc/http and @neoc/websocket ones run against servers in the process); `cargo deny check` below needs
		-- network.
		{
			heading = "scripts/check-toolchain-pin.luau",
			argv = { process.execPath(), "run", `{root}/scripts/check-toolchain-pin.luau` },
		},
		{ heading = "cargo deny check", argv = { "cargo", "deny", "check" } },
		{
			heading = "cargo check --workspace --all-targets --locked",
			argv = { "cargo", "check", "--workspace", "--all-targets", "--locked" },
		},
	}
	for _, s in steps do
		local code = step(s.heading, s.argv)
		if code ~= 0 then
			return code
		end
	end

	print("\nneoc checks passed")
	return 0
end

tooling.guard(main)
