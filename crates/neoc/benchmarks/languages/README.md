# The language itself, in five runtimes

The same ten kinds of work in Luau, Python, JavaScript and LuaJIT, without a library. Each file prints `name best median result` in milliseconds; the results must agree.

```sh
neoc run bench.luau
python3 bench.py
node bench.mjs    # or bun
luajit bench.lua
```

Alternate the runtimes over several rounds and compare the best of each. [Journal](../../../../_docs/performance/log/2026-12-23-native-code-for-hot-functions.md)
