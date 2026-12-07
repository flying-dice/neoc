local thread = require("@neoc/thread")
local code = "local input = ...; return string.rep(input.text, input.count)"
local input = { text = "worker-output-", count = 32 }
return {
    { "offload-and-join-string-result", function()
        return assert(assert(thread.spawn(code, input)):await())
    end, string.rep(input.text, input.count) },
}
