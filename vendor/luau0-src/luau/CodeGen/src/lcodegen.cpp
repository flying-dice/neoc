// This file is part of the Luau programming language and is licensed under MIT License; see LICENSE.txt for details
#include "luacodegen.h"

#include "Luau/CodeGen.h"

#include "lapi.h"
#include "lstate.h"

int luau_codegen_supported()
{
    return Luau::CodeGen::isSupported();
}

void luau_codegen_create(lua_State* L)
{
    Luau::CodeGen::createShared(L); // NEOC: before, create(L)
}

void luau_codegen_compile(lua_State* L, int idx)
{
    Luau::CodeGen::CompilationOptions options;
    Luau::CodeGen::compile(L, idx, options);
}

int luau_codegen_isnative(lua_State* L, int idx)
{
    return lua_isLfunction(L, idx) && clvalue(luaA_toobject(L, idx))->l.p->execdata != nullptr;
}
