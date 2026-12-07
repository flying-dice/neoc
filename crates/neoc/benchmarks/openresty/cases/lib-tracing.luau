local tracing = require("@neoc/tracing")
return {
    { "emit-warning-to-stderr", function()
        tracing.warn("baseline-tracing-event")
        return true
    end, true },
}
