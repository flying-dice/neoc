// The C++ half of `@lute/luau` for neoc: what `luau.cpp` and `resolvemodule.cpp` share, and the entry point the Rust
// crate opens the module by.
#pragma once

#include "lua.h"

// Lute's `resolveModule_luau` (`lute/luau/src/resolvemodule.cpp`): `luau.resolveModule(path, "@<requirer>")`.
int resolveModule_luau(lua_State* L);

// Pushes `@lute/luau`'s table, as Lute's `luteopen_luau` does. A `lua_CFunction`: the engine calls it, so an error it
// raises (a C++ exception, as mlua's Luau is built) unwinds only C++ frames, up to the engine's protected call.
extern "C" int neoc_luteopen_luau(lua_State* L);
