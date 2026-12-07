# Granting a script a module

Allow the module by its exact name. For a repeatable run in CI, specify the capabilities the script needs and disable prompting:

```sh
neoc run --no-prompt --allow @neoc/base64 -e 'print(require("@neoc/base64").encode("hello"))'
```

This prints `aGVsbG8=`. For multiple modules, repeat `--allow` or use a comma-separated list. To keep a project’s choice, put names in the `allow` array of its `neoc.json`. A built-in module is granted by the name it is required by, `@neoc/<name>` or `@lute/<name>`; neoc refuses to start when such a grant names no module it carries, and a former name (`--allow std:fs`) says its new one ([journal](../require-uri/log/2026-12-07-neocs-library-moves-to-neoc.md)).

To configure a whole process tree, such as a CI job or a Lute project whose tests start `neoc` again, set `NEOC_ALLOW` with the same comma-separated names. It adds to `--allow` and `neoc.json` and replaces neither. Every `neoc` started below it inherits the grant, where a flag stays with its own command:

```sh
NEOC_ALLOW=@neoc/base64 neoc run --no-prompt -e 'print(require("@neoc/base64").encode("hello"))'
```

A compiled executable ignores `NEOC_ALLOW`, as it ignores `--allow`. No environment variable is spelt `-A`, but naming a module that starts programs, such as `NEOC_ALLOW=@lute/process`, is effectively full trust for the whole process tree. Review those entries when running someone else’s project. A grant gives the script the full capability of that module. Granting `@neoc/fs`, for example, allows filesystem operations with the process’s rights.

Loading your own Luau helper requires no prompt. If that helper imports a protected module, the permission check still applies. At a terminal neoc can ask at first use. With `--no-prompt`, a missing permission yields an error naming the module and call site.

The same holds for Lute's library. `@std/*` modules need no grant, but the native `@lute/*` modules they load do, by those names. `@std/path` needs two grants even when it only joins paths:

```sh
neoc run --no-prompt --allow @lute/system,@lute/process \
  -e 'local path = require("@std/path"); print(path.format(path.join("a", "b")))'
```

This prints `a/b`, but it is not least privilege. `@lute/process`, which `@std/path` loads, trusts the script to run any program (`process.run`, `process.system`) and to read and write the environment (`process.env`), the same trust as `@neoc/process`. A program it starts can be `neoc -A`, so the grant is effectively full trust. neoc keeps one grant per module, and a grant trusts everything the module can do ([decision 031](../../crates/neoc/requirements/decisions/031-a-grant-trusts-everything-the-module-can-do.md)). Grant `@lute/process`, and so `@std/path`, only to code you would run with `-A`. If you granted it for path handling before, review the `allow` lists in your `neoc.json` files and trust store. `@lute/system` reveals the host name and memory figures.

Three more `@lute/*` grants each trust the script with a whole capability:

- **`@lute/net`** trusts the script to open listening sockets and to make outbound HTTP and WebSocket requests to any host. A server binds `127.0.0.1:3000` unless the script names another address, and reads a request body of up to 64 MiB. Requests follow redirects and honour the proxy variables (`http_proxy`, `https_proxy`, `all_proxy`, `no_proxy`) as curl does. `@lute/net/client` and `@lute/net/server` can be granted separately. `@lute/net` grants both.
- **`@lute/vm`** trusts the script to start a child VM that runs with every grant the parent holds, and no more. The child's built-ins are read-only when the parent's are. Granting `@lute/vm` together with `@lute/fs` hands both to any module the script starts in a child.
- **`@lute/luau`** trusts the script to parse, compile and load Luau that it builds. Its `resolveModule` can test whether a `.luau` file exists **anywhere on disk**, from any requirer path the script names. `require` in a script needs no grant to read Luau files on disk either: it starts from the requiring file, but an absolute alias or `package.path` reaches anywhere ([where a path stops](../require-uri/neoc.md)). Only a package and a NeoCloud app keep `require` inside their own files. On the way it runs any `.config.luau` it meets, in a separate sandbox that is stopped after 2 seconds.

```sh
neoc run --no-prompt --allow @lute/luau \
  -e 'print(require("@lute/luau").parse("const x = 1").root.statements[1].localKeyword.text)'
```

This prints `const`. Grant `@lute/net` and `@lute/vm` only to code you would trust with the network and with every other grant you give it.

[Journal: what @lute/net, @lute/vm and @lute/luau trust](log/2026-12-06-net-vm-and-luau-grants.md) · [Journal: the @lute/process grant is full trust](log/2026-12-06-lute-process-grant-is-full-trust.md) · [Journal: NEOC_ALLOW reaches child processes](log/2026-12-06-neoc-allow-reaches-child-processes.md) · [Journal: Lute's library needs native grants](log/2026-12-06-lutes-library-needs-native-grants.md) · [Journal: where grants live](log/2026-12-04-who-approves-a-new-dependency.md) · [CLI permission choices](../../crates/neoc/requirements/designs/001-permission-prompt-and-refusal.md)
