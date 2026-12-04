local expected = string.rep("worker-output-", 32)
return {
    { "offload-and-join-string-result", function()
        local ok, value = ngx.run_worker_thread("bench", "string", "rep", "worker-output-", 32)
        assert(ok, value)
        return value
    end, expected },
}
