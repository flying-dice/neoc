-- Generic in-process timing for one module's operations. Nothing here knows about the module.
-- The same file runs under neoc (Luau), under Lute (Luau) and under OpenResty's LuaJIT, so every
-- side is timed by identical code: warm up, time a batch, print one line per operation.
--
-- Script arguments (neoc: after `--`; Lute and LuaJIT: after the script) are key=value options:
--   only=<operation>   run one operation          (profiling)
--   iterations=<n>     timed calls per operation  (default 25)
--   warmups=<n>        untimed calls first        (default 10)
--   check=false        skip the result line
local harness = {}

-- Lute has no `arg` global: its script arguments are `process.args`, and `os.clock` is its monotonic clock.
local lute_args
if not jit and rawget(_G, "_NEOC_ARGS") == nil and rawget(_G, "arg") == nil and rawget(_G, "os") and os.clock then
  local found, process = pcall(require, "@lute/process")
  if found then
    lute_args = process.args
  end
end

local options = {}
for _, word in ipairs(lute_args or rawget(_G, "_NEOC_ARGS") or rawget(_G, "arg") or {}) do
  local key, value = string.match(word, "^([%w_]+)=(.*)$")
  if key then
    options[key] = value
  end
end

-- stopwatch() starts a monotonic clock and returns a function giving the seconds since.
local stopwatch
if jit then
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
  stopwatch = function()
    local start = now()
    return function()
      return now() - start
    end
  end
elseif lute_args then
  -- Lute: Luau's os.clock is monotonic.
  stopwatch = function()
    local start = os.clock()
    return function()
      return os.clock() - start
    end
  end
else
  -- neoc has no os library; std:time's Instant is its monotonic clock.
  local time = require("std:time")
  stopwatch = function()
    local start = time.Instant.now()
    return function()
      return start:elapsed():as_secs_f64()
    end
  end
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

local function measure(op, warmups, iterations)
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
  local elapsed = stopwatch()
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
-- decode it again); without it the result itself is compared.
function harness.run(operations)
  local warmups = tonumber(options.warmups) or 10
  local iterations = tonumber(options.iterations) or 25
  local found = false
  for _, op in ipairs(operations) do
    if not options.only or options.only == op.name then
      found = true
      measure(op, warmups, iterations)
    end
  end
  if not found then
    error("no operation named " .. tostring(options.only))
  end
end

return harness
