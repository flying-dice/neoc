return {
    { "poll-unfired-shutdown-signal", function() return ngx.worker.exiting() end, false },
}
