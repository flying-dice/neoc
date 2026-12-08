--!nocheck
-- `docker run` for the command-line programs: neoc and the neocloud CLI, as the suites call them.
--
-- One seam, two shapes:
--
--   argv(...)           the docker command for one invocation (used by the Sandbox, which knows exactly which environment
--                       variables a test set).
--   writeWrapper(...)   an executable /bin/sh script that stands in for the binary where a test runs it itself (a program
--                       started by a test, `exec "$0"` in a shell, a terminal): it forwards its arguments, its working
--                       directory and the environment that matters.
--
-- The temp root is mounted at the same path in the container, so every path a test passes means the same thing on both
-- sides. The container runs as the invoking user, so files it writes in the mount stay deletable.

local proc = require("./proc")

local M = {}

local FORWARD_PREFIXES = { "NEOC_", "NEOCLOUD_", "LUA_", "XDG_" }
local FORWARD_NAMES = { "TERM", "NO_COLOR", "CLICOLOR_FORCE", "RUST_BACKTRACE", "RUST_LOG", "HOME" }

local uidgid: string? = nil
local function user(): string
	if uidgid == nil then
		uidgid = string.gsub(proc.run({ "/bin/sh", "-c", 'echo "$(id -u):$(id -g)"' }).stdout, "%s+$", "")
	end
	return uidgid :: string
end

--- `docker run --rm -i [-t] -v <mount>:<mount> -w <cwd> -e ... [--entrypoint exe] <image> <args...>`.
function M.argv(image: string, args: { string }, o: {
	mount: string,
	cwd: string,
	env: { [string]: string },
	tty: boolean?,
	exe: string?,
	network: string?,
	user: boolean?,
}): { string }
	local cmd = { "docker", "run", "--rm", "-i", "--init" }
	if o.tty then
		table.insert(cmd, "-t")
	end
	if o.user ~= false then
		table.insert(cmd, "--user")
		table.insert(cmd, user())
	end
	if o.network then
		table.insert(cmd, "--network")
		table.insert(cmd, o.network)
	end
	for _, a in { "-v", `{o.mount}:{o.mount}`, "-w", o.cwd } do
		table.insert(cmd, a)
	end
	local keys = {}
	for k in o.env do
		table.insert(keys, k)
	end
	table.sort(keys)
	for _, k in keys do
		table.insert(cmd, "-e")
		table.insert(cmd, `{k}={o.env[k]}`)
	end
	if o.exe ~= nil then
		table.insert(cmd, "--entrypoint")
		table.insert(cmd, o.exe)
	end
	table.insert(cmd, image)
	for _, a in args do
		table.insert(cmd, tostring(a))
	end
	return cmd
end

--- The part of an environment that is forwarded into a container.
function M.forwarded(env: { [string]: string }): { [string]: string }
	local out = {}
	for k, v in env do
		local keep = table.find(FORWARD_NAMES, k) ~= nil
		for _, p in FORWARD_PREFIXES do
			if string.sub(k, 1, #p) == p then
				keep = true
			end
		end
		if keep then
			out[k] = v
		end
	end
	return out
end


--- An executable `path` that runs the image's entrypoint with its own arguments.
---
--- `rewrite` maps strings found in arguments and NEOCLOUD_* values (a node's host-side URL) to what the container must
--- use instead (its address on the compose network); what the program prints is mapped back. `home` pins HOME (the
--- host's HOME means nothing inside).
function M.writeWrapper(path: string, image: string, mount: string, network: string?, rewrite: { [string]: string }?, home: string?): string
	local q = proc.quote
	local from, to = "", ""
	for k, v in rewrite or {} do
		from, to = k, v
	end
	local template = [=[#!/bin/sh
# written by spec/harness/dockerrun.luau: runs the image's entrypoint with these arguments
IMAGE=@IMAGE@
MOUNT=@MOUNT@
NETWORK=@NETWORK@
FROM=@FROM@
TO=@TO@
HOMEPIN=@HOME@
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fix() { if [ -n "$FROM" ]; then printf '%s' "$1" | sed "s|$FROM|$TO|g"; else printf '%s' "$1"; fi; }
{
  printf '%s\n' run --rm -i --init
  if [ -t 0 ]; then printf '%s\n' -t; fi
  printf '%s\n' --user "$(id -u):$(id -g)"
  if [ -n "$NETWORK" ]; then printf '%s\n' --network "$NETWORK"; fi
  printf '%s\n' -v "$MOUNT:$MOUNT" -w "$PWD"
  env | grep -E '^(NEOC_|NEOCLOUD_|LUA_|XDG_)' | while IFS= read -r kv; do printf '%s\n' -e "$(fix "$kv")"; done
  for name in TERM NO_COLOR CLICOLOR_FORCE RUST_BACKTRACE RUST_LOG; do
    eval "set_=\${$name+x}"
    if [ -n "$set_" ]; then eval "v=\$$name"; printf '%s\n' -e "$name=$v"; fi
  done
  if [ -n "$HOMEPIN" ]; then printf '%s\n' -e "HOME=$HOMEPIN"; elif [ -n "$HOME" ]; then printf '%s\n' -e "HOME=$HOME"; fi
  printf '%s\n' "$IMAGE"
  for a in "$@"; do fix "$a"; printf '\n'; done
} > "$tmp/args"
IFS='
'
set -f
set -- $(cat "$tmp/args")
if [ -t 0 ] || [ -z "$FROM" ]; then rm -rf "$tmp"; trap - EXIT; exec docker "$@"; fi
# the output goes back through a rewrite, so docker cannot be exec'd: it runs in the background, TERM, INT and HUP are
# passed on to it, and this script waits for it and for the rewriting seds
# sed must pass each line on as it comes (`logs -f`): -u is GNU's switch, -l the BSD one
if sed -u '' </dev/null >/dev/null 2>&1; then lines=-u; else lines=-l; fi
mkfifo "$tmp/out" "$tmp/err"
sed $lines "s|$TO|$FROM|g" < "$tmp/err" >&2 &
sed $lines "s|$TO|$FROM|g" < "$tmp/out" &
# a background command gets /dev/null as stdin before its own redirections (dash applies it first, so `<&0` would hand
# docker /dev/null): keep ours on fd 3 and give docker that
exec 3<&0
docker "$@" > "$tmp/out" 2> "$tmp/err" <&3 3<&- &
exec 3<&-
dp=$!
trap 'kill -TERM $dp 2>/dev/null' TERM INT HUP
wait $dp
rc=$?
if kill -0 $dp 2>/dev/null; then wait $dp; rc=$?; fi
wait
exit $rc
]=]
	local text = template
	for key, value in { IMAGE = image, MOUNT = mount, NETWORK = network or "", FROM = from, TO = to, HOME = home or "" } do
		text = string.gsub(text, "@" .. key .. "@", function()
			return q(value)
		end)
	end
	proc.write(path, text, "755")
	return path
end

return M
