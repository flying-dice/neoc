-- The runner wraps the fixture in make_cases() above this line.
local cases = make_cases()
local time = require("@neoc/time")
local index, count = tonumber(_NEOC_ARGS[1]), tonumber(_NEOC_ARGS[2])
for _, case in ipairs(cases) do
    assert(case[2]() == case[3], case[1] .. " produced the wrong result")
end
if index == 0 then
    assert(#cases >= 2, "provide a target and a guard workload")
    for _, case in ipairs(cases) do print(case[1]) end
    return
end
local name, run, expected = unpack(cases[index])
for _ = 1, 8 do assert(run() == expected, name) end
local last
local start = time.now()
for _ = 1, count do last = run() end
local nanos = start:elapsed():as_nanos()
assert(last == expected, name .. " produced the wrong result after timing")
print(string.format("%.0f", nanos))
