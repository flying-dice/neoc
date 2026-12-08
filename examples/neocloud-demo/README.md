# neocloud-demo

A NeoCloud app that uses a Luau library, [`text_utils`](../text_utils), bundled into the one file that is deployed.
`GET /?title=Héllo, Wörld!` answers:

```json
{ "title": "Héllo, Wörld!", "slug": "hello-world", "words": 2, "short": "Héllo, …" }
```

- `neocloud.json` declares everything the code requires (zero trust): `neocloud:http`, `@neoc/json` and `@neoc/unicode`
  (which `text_utils` loads).
- `main.luau` is the app. It `require`s the library like any module.

## The library

**`text_utils` (Luau)** is a neighbour file: NeoCloud finds it through `package.path` (`./?.luau`, the app's root). To
keep one copy of the library, the app is **bundled** with `LUA_PATH` pointing at it, so it is written into the one file
that is deployed: `LUA_PATH="../text_utils/?.luau;;" neoc bundle main.luau -o app.luau`. The bundle's header carries
`neocloud.json`. (Copying `text_utils.luau` into this folder and deploying the folder works just as well.)

**No native library, for now.** This demo used to load [`fast_hash`](../fast_hash), a native module an operator
installed where the node's `LUA_CPATH` named. That lookup is retired
([NEOC-728](https://flying-dice.atlassian.net/browse/NEOC-728)): a node reads no `LUA_CPATH`, and NeoCloud loads no
native module until an app carries its own in its `.app.ntar`
([NEOC-768](https://flying-dice.atlassian.net/browse/NEOC-768)). See "Native modules" in the
[NeoCloud README](../../crates/neocloud/README.md).

## Walkthrough

From the repository root (`cargo build -p neoc -p neocloud` first).

```sh
# 1. start a scratch node (own data directory and port; first run downloads Postgres, about 20 s)
target/debug/neocloud serve --listen 127.0.0.1:18540 --node ex --data-dir /tmp/ex-data
```

In another terminal:

```sh
# 2. bundle the app: text_utils is read through LUA_PATH and written into the bundle
(cd examples/neocloud-demo && LUA_PATH='../text_utils/?.luau;;' ../../target/debug/neoc bundle main.luau -o /tmp/neocloud-demo.luau)

# 3. deploy it; --grant-declared grants what neocloud.json declares
target/debug/neocloud deploy /tmp/neocloud-demo.luau --url http://127.0.0.1:18540 --grant-declared

# 4. call it
curl 'http://127.0.0.1:18540/apps/neocloud-demo/?title=H%C3%A9llo,%20W%C3%B6rld!'
```

Without `--grant-declared` the declared modules stay *pending* (on a terminal `deploy` asks); grant them in the console
instead, at <http://127.0.0.1:18540/console/>: the app's **Environment** page, *Add module*. Stop the scratch node with
Ctrl-C and remove `/tmp/ex-data`.
