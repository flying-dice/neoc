-- Generic in-process timing for one module's operations. Nothing here knows about the module.
-- The same file runs under neoc (Luau), under Lute (Luau) and under OpenResty's LuaJIT, so every
-- side is timed by identical code: warm up, time a batch, print one line per operation.
--
-- The kit tells each side what it runs on, explicitly, as an option: runtime=neoc, runtime=lute or runtime=luajit.
-- Nothing is guessed from what the runtime has loaded (neoc with @lute/process granted has what Lute has).
-- Run by hand without it, a script on LuaJIT (the `jit` global is LuaJIT's own) is luajit, any other neoc.
--
-- When it has run every requested operation the harness prints its completion record, the line
-- `neoc-kit-harness: done <nonce>`, where <nonce> is the value of the `nonce=` option (the kit makes one up for each
-- run, so nothing a script prints can pass for the record; run by hand without one, the line is
-- `neoc-kit-harness: done`). A side that exits without it has not finished, whatever its exit status (Lute v1.0.0
-- exits 0 after an uncaught error that follows a wait), and the kit fails it. An operation a side does not offer is
-- `unsupported` or left out, and the side still prints the record.
--
-- Script arguments (after the script, on neoc as on LuaJIT) are key=value options, read from `_NEOC_ARGS` (neoc)
-- or `arg` (LuaJIT). Lute has neither: a Lute script hands its arguments over, `harness.run(operations, process.args)`
-- with `local process = require("@lute/process")`. The options:
--   runtime=<name>     neoc, lute or luajit      (the kit sets it)
--   only=<operation>   run one operation          (profiling)
--   iterations=<n>     timed calls per operation  (default 25)
--   warmups=<n>        untimed calls first        (default 10)
--   check=false        skip the result line
--   nonce=<token>      echoed back in the completion record (the kit sets it)
local harness = {}

-- The key=value words of `args` as a table.
local function parse(args)
  local options = {}
  for _, word in ipairs(args) do
    local key, value = string.match(word, "^([%w_]+)=(.*)$")
    if key then
      options[key] = value
    end
  end
  return options
end

-- stopwatch(runtime) returns a function that starts a monotonic clock and returns a function giving the seconds since.
local function stopwatch(runtime)
  if runtime == "luajit" then
    -- LuaJIT's os.clock is CPU time; read the monotonic wall clock instead.
    local ffi = require("ffi")
    ffi.cdef([[
        typedef struct { long tv_sec; long tv_nsec; } bench_timespec;
        int clock_gettime(int clock_id, bench_timespec *tp);
    ]])
    local monotonic = ffi.os == "OSX" and 6 or 1
    local ts = ffi.new("bench_timespec")
    local function now()
      ffi.C.clock_gettime(monotonic, ts)
      return tonumber(ts.tv_sec) + tonumber(ts.tv_nsec) * 1e-9
    end
    return function()
      local start = now()
      return function()
        return now() - start
      end
    end
  elseif runtime == "lute" then
    -- Lute: Luau's os.clock is monotonic.
    return function()
      local start = os.clock()
      return function()
        return os.clock() - start
      end
    end
  elseif runtime == "neoc" then
    -- neoc: @neoc/time's Instant is its monotonic clock.
    local found, time = pcall(require, "@neoc/time")
    if not found then
      error(
        "harness: runtime=neoc needs @neoc/time (neoc run --allow @neoc/time); a Lute script runs as runtime=lute and "
          .. "passes process.args: harness.run(operations, process.args)",
        0
      )
    end
    return function()
      local start = time.Instant.now()
      return function()
        return start:elapsed():as_secs_f64()
      end
    end
  end
  error("harness: unknown runtime " .. tostring(runtime) .. " (neoc, lute or luajit)", 0)
end

-- A runtime-independent rendering of a value, so the runner can compare both sides' results.
local function canonical(value)
  local kind = type(value)
  if kind == "table" then
    local parts = {}
    if #value > 0 then
      for i = 1, #value do
        parts[i] = canonical(value[i])
      end
      return "[" .. table.concat(parts, ",") .. "]"
    end
    local keys = {}
    for key in pairs(value) do
      keys[#keys + 1] = key
    end
    table.sort(keys)
    for i, key in ipairs(keys) do
      parts[i] = string.format("%q", key) .. "=" .. canonical(value[key])
    end
    return "{" .. table.concat(parts, ",") .. "}"
  elseif kind == "number" then
    return string.format("%.17g", value)
  elseif kind == "string" then
    return string.format("%q", value)
  elseif kind == "userdata" then
    -- A sentinel such as a JSON library's null; its address differs between runtimes.
    return "userdata"
  end
  return tostring(value)
end

local function oneline(message)
  return (string.gsub(tostring(message), "%s+", " "))
end

local function measure(op, options, start_clock)
  local warmups = tonumber(options.warmups) or 10
  local iterations = tonumber(options.iterations) or 25
  local fn, input = op.fn, op.input
  if fn == nil then
    print("unsupported " .. op.name)
    return
  end
  -- The first call doubles as a warm-up and as the check that the operation works at all.
  local ok, result = pcall(fn, input)
  if not ok then
    print("error " .. op.name .. " " .. oneline(result))
    return
  end
  for _ = 2, warmups do
    result = fn(input)
  end
  local elapsed = start_clock()
  for _ = 1, iterations do
    fn(input)
  end
  elapsed = elapsed()
  print(string.format("time %s %.9f", op.name, elapsed / math.max(iterations, 1)))
  if options.check ~= "false" then
    local checked, value = pcall(function()
      if op.check then
        return op.check(result)
      end
      return result
    end)
    print("check " .. op.name .. " " .. (checked and canonical(value) or ("ERROR " .. oneline(value))))
  end
end

-- operations: a list of { name, fn, input, check }. A nil fn means this runtime's library has no
-- such operation. `check` turns a result into the value all sides must agree on (for an encoder:
-- decode it again); without it the result itself is compared. `args` are the script's arguments
-- (a Lute script passes process.args; neoc and LuaJIT scripts pass nothing). harness.runtime is
-- the runtime the options named, once `run` has begun.
function harness.run(operations, args)
  -- Under neoc, a module required by path (`require("./harness")`) has a global table of its own, with no
  -- `_NEOC_ARGS`: a script that requires the harness that way passes them, `harness.run(operations, _NEOC_ARGS)`;
  -- `require("harness")`, as bench.lua does, shares the script's globals.
  local options = parse(args or _NEOC_ARGS or arg or {})
  harness.runtime = options.runtime or (jit and "luajit" or "neoc")
  local start_clock = stopwatch(harness.runtime)
  local found = false
  for _, op in ipairs(operations) do
    if not options.only or options.only == op.name then
      found = true
      measure(op, options, start_clock)
    end
  end
  -- a reference that omits every unsupported operation passes none: that is fine, unless one was asked for by name
  if options.only and not found then
    error("no operation named " .. tostring(options.only))
  end
  print("neoc-kit-harness: done" .. (options.nonce and (" " .. options.nonce) or ""))
end

return harness
