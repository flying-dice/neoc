local function add(a, b) return a + b end
return {
    { "spawn-await-return-value", function()
        local child = ngx.thread.spawn(add, 11, 31)
        local ok, result = ngx.thread.wait(child)
        assert(ok, result)
        return result
    end, 42 },
}
