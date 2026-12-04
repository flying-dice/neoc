return {
    { "emit-warning-to-stderr", function()
        ngx.log(ngx.WARN, "baseline-tracing-event")
        return true
    end, true },
}
