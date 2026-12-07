# What a NeoCloud app starts with

An app starts with Luau’s language facilities and can load its own Luau files from its bundle. Since [2026-12-06](log/2026-12-06-lutes-built-ins-read-only.md) those facilities are the libraries Lute offers, so `os` (time only: `clock`, `date`, `difftime`, `time`), `debug` (`info`, `traceback`), `vector`, `integer` and `gcinfo` are available too. None reaches the node. `collectgarbage("count")` gives the heap's size in whole KiB, as `gcinfo()` does. A collection (`collectgarbage()` or `"collect"`) raises `collectgarbage must be called with 'count'`, because an app's time budget cannot interrupt one; `neoc run` allows it ([journal](log/2026-12-07-collectgarbage-beyond-lute.md)). `coroutine.close` is there too, as in Lute, and cancelling a `@neoc/task` task or closing its thread lets go of the call it waits on at once: a fetch is closed, not left to the collector ([journal](log/2026-12-06-threads-run-in-lutes-order.md)). An app’s built-ins stay writable; `neoc run` makes them read-only. NeoCloud routes `print` to the app log. A failed call's error log keeps the frame of every local function on the way to the failing line (`main.luau:2: in function 'check'`, then the function that called it): apps keep the compiler settings they had (optimisation level 1), where `neoc run` takes Lute's and inlines a local function called once ([journal](log/2026-12-07-a-script-runs-as-lute-run-runs-it.md)). To get app configuration, declare and grant `neocloud:env`, then call `require("neocloud:env").get("NAME")`. It looks up the app’s variable first, then its secret. The node’s process environment is outside the app’s offered modules.

A handler can use values the platform hands it. For example, this route needs the `neocloud:http` grant. A JSON POST with `{"name":"Ada"}` yields the response `Ada`.

```luau
local http = require("neocloud:http")
http.on_request(function(req)
    return req:json():get("name")
end)
```

`req:json()` returns a handle with its own methods. Calling `:get()` on it needs no extra grant. Declare and grant `@neoc/json` when you want to import that module yourself, for example to construct a new document. Loaded modules and their state belong to one VM. Store data that must survive eviction, deployment or routing to another VM in an app resource.

[Journal: what the host supplies](log/2026-12-04-what-the-host-supplies.md) · [Journal: Lute's built-ins](log/2026-12-06-lutes-built-ins-read-only.md) · [Journal: threads in Lute's order](log/2026-12-06-threads-run-in-lutes-order.md) · [Journal: full frames in error logs](log/2026-12-07-a-script-runs-as-lute-run-runs-it.md) · [Journal: collectgarbage beyond Lute](log/2026-12-07-collectgarbage-beyond-lute.md) · [Platform values and grants](../../crates/neocloud/requirements/decisions/034-hand-platform-values-to-apps-without-a-grant.md)
