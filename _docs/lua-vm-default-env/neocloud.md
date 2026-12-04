# What a NeoCloud app starts with

An app starts with Luau’s language facilities and can load its own Luau files from its bundle. NeoCloud routes `print` to the app log. To get app configuration, declare and grant `neocloud:env`, then call `require("neocloud:env").get("NAME")`. It looks up the app’s variable first, then its secret. The node’s process environment is outside the app’s offered modules.

A handler can use values the platform hands it. For example, this route needs the `neocloud:http` grant. A JSON POST with `{"name":"Ada"}` yields the response `Ada`.

```luau
local http = require("neocloud:http")
http.on_request(function(req)
    return req:json():get("name")
end)
```

`req:json()` returns a handle with its own methods. Calling `:get()` on it needs no extra grant. Declare and grant `lib:json` when you want to import that module yourself, for example to construct a new document. Loaded modules and their state belong to one VM. Store data that must survive eviction, deployment or routing to another VM in an app resource.

[Journal: what the host supplies](log/2026-12-04-what-the-host-supplies.md) · [Platform values and grants](../../crates/neocloud/requirements/decisions/034-hand-platform-values-to-apps-without-a-grant.md)
