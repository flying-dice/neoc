# 2026-12-06 · What @lute/net, @lute/vm and @lute/luau trust

neoc now builds three more of Lute's native modules. Each is granted by its `@lute/` name, and each grant reaches further than the script's own folder.

It holds for `neoc run` at Lute v1.0.0:

- `@lute/net` opens listening sockets (the server binds `127.0.0.1:3000` unless told otherwise) and makes outbound HTTP and WebSocket requests to any host. The client follows redirects and honours `http_proxy`, `https_proxy`, `all_proxy` and `no_proxy` as curl does. The server reads request bodies of up to 64 MiB and answers a longer one `413`. Lute sets no limit.
- `@lute/vm` starts a child VM with every grant the parent holds, and no more. Under `--allow @lute/vm` alone, the child is refused `@lute/fs`. Under `-A`, it gets `@lute/fs`. The child's built-ins are read-only when the parent's are.
- `@lute/luau`'s `resolveModule` tests whether a `.luau` file exists anywhere on disk, given a requirer path anywhere on disk. `require` cannot reach outside the script's folder this way. A `.config.luau` met on the way runs in a separate sandbox and is stopped after 2 seconds, as Luau's own `require` stops one. Lute sets no limit, so there a config that never ends hangs the call.

```sh
neoc run --no-prompt --allow @lute/luau \
  -e 'print(require("@lute/luau").parse("const x = 1").root.statements[1].localKeyword.text)'
# const
```

In practice, `@lute/net` is a network grant and `@lute/vm` multiplies whatever else is granted. `@lute/luau` is safe for parsing and formatting tools, but it lets a script map which files exist on the machine. NeoCloud offers none of the three to apps. [Module docs: @lute/net client](../../../crates/neoc-vm-lute-native/net/src/client.rs) · [@lute/vm](../../../crates/neoc-vm-lute-native/vm/src/lib.rs) · [@lute/luau](../../../crates/neoc-vm-lute-native/luau/src/lib.rs) · [Sandbox check](../../../crates/neocloud/crates/sandbox/tests/lute_modules.rs) · [Story 030](../../../crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md)

Superseded in part on 2026-12-07: a script run by an absolute path can climb to the file system's root, so `require` is not confined to its folder. [An absolute path climbs to its root](../../require-uri/log/2026-12-07-an-absolute-path-climbs-to-its-root.md)
