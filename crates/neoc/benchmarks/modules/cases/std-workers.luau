local workers = require("@neoc/workers")
local signal = workers.on_shutdown()
assert(signal:is_fired() == false)
local ok, err = pcall(signal.is_fired, signal, "extra")
assert(not ok and tostring(err):find("@neoc/workers.ShutdownSignal:is_fired", 1, true))

return {
    { "acquire-shutdown-signal", function() return type(workers.on_shutdown()) end, "userdata" },
    { "poll-unfired-shutdown-signal", function() return signal:is_fired() end, false },
}
