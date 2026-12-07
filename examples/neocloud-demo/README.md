# neocloud-demo

A NeoCloud app that uses **both kinds of library**: [`text_utils`](../text_utils) (Luau) and [`fast_hash`](../fast_hash)
(native). `GET /?title=Héllo, Wörld!` answers:

```json
{ "title": "Héllo, Wörld!", "slug": "hello-world", "words": 2, "short": "Héllo, …", "hash": "…", "shard": 3 }
```

- `neocloud.json` declares everything the code requires (zero trust): `neocloud:http`, `@neoc/json`, `@neoc/unicode` (which
  `text_utils` loads) and `fast_hash` (native).
- `main.luau` is the app. It `require`s both libraries like any module; nothing else about the app knows which is which.

## The two libraries

- **`text_utils` (Luau)** is a neighbour file: NeoCloud finds it through `package.path` (`./?.luau`, the app's root).
  To keep one copy of the library, the app is **bundled** with `LUA_PATH` pointing at it, so it is written into the
  one file that is deployed: `LUA_PATH="../text_utils/?.luau;;" neoc bundle main.luau -o app.luau`. The bundle's header
  carries `neocloud.json`. (Copying `text_utils.luau` into this folder and deploying the folder works just as well.)
- **`fast_hash` (native)** stays a `require` in the bundle. The operator builds it and starts the node with
  `LUA_CPATH` naming the directory that holds `libfast_hash.<ext>`; the node offers it as a grantable `native` module
  and the app is granted it.

## Walkthrough

From the repository root (`cargo build -p neoc -p neocloud` first, then Rust and `bun` as needed).

```sh
# 1. build the native library (cargo reads .cargo/config.toml from the folder it runs in: build from there)
(cd examples/fast_hash && cargo build --release)

# 2. as the operator: install it in a directory (.so on Linux)
mkdir -p /tmp/ex-native
cp examples/fast_hash/target/release/libfast_hash.dylib /tmp/ex-native/

# 3. start a scratch node with LUA_CPATH naming it (own data directory and port; first run downloads Postgres, about 20 s)
LUA_CPATH='/tmp/ex-native/lib?.dylib;/tmp/ex-native/lib?.so;;' \
  target/debug/neocloud serve --listen 127.0.0.1:18540 --node ex --data-dir /tmp/ex-data
```

In another terminal:

```sh
# 4. bundle the app: text_utils is read through LUA_PATH and written into the bundle
(cd examples/neocloud-demo && LUA_PATH='../text_utils/?.luau;;' ../../target/debug/neoc bundle main.luau -o /tmp/neocloud-demo.luau)

# 5. deploy it; --grant-declared grants what neocloud.json declares, `fast_hash` included
target/debug/neocloud deploy /tmp/neocloud-demo.luau --url http://127.0.0.1:18540 --grant-declared

# 6. call it
curl 'http://127.0.0.1:18540/apps/neocloud-demo/?title=H%C3%A9llo,%20W%C3%B6rld!'
```

Without `--grant-declared` the declared modules stay *pending* (on a terminal `deploy` asks); grant `fast_hash` in the
console instead, at <http://127.0.0.1:18540/console/>: the app's **Environment** page, *Add module*, **Native**.
Until it is granted the app can't run, and the error says `fast_hash isn't granted to neocloud-demo`.

On a cluster, install the library and set `LUA_CPATH` on every node, and restart them: the directories are read at
startup. Stop the scratch node with Ctrl-C and remove `/tmp/ex-native` and `/tmp/ex-data`.
