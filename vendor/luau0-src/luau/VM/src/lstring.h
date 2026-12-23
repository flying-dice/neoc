// This file is part of the Luau programming language and is licensed under MIT License; see LICENSE.txt for details
// This code is based on Lua 5.x implementation licensed under MIT License; see lua_LICENSE.txt for details
#pragma once

#include "lobject.h"
#include "lstate.h"

// string size limit
#define MAXSSIZE (1 << 30)

// string atoms are not defined by default; the storage is 16-bit integer
#define ATOM_UNDEF -32768

// NEOC: see recentstrings in lstate.h; sizes are in slots, and powers of 2
#define LUA_RECENTWAYS 4
#define LUA_MINRECENT 256
#define LUA_MAXRECENT (1 << 14)      // 128 KB: more only where strings do repeat, see growrecent
#define LUA_RECENTLENGTH 128         // longer strings are never looked for

#define sizestring(len) (offsetof(TString, data) + len + 1)

#define luaS_new(L, s) (luaS_newlstr(L, s, strlen(s)))
#define luaS_newliteral(L, s) (luaS_newlstr(L, "" s, (sizeof(s) / sizeof(char)) - 1))

#define luaS_fix(s) l_setbit((s)->marked, FIXEDBIT)

#define luaS_updateatom(L, ts) \
    { \
        if (ts->atom == ATOM_UNDEF) \
            ts->atom = L->global->cb.useratom ? L->global->cb.useratom(L, ts->data, ts->len) : -1; \
    }

LUAI_FUNC unsigned int luaS_hash(const char* str, size_t len);

LUAI_FUNC void luaS_resize(lua_State* L, int newsize);

LUAI_FUNC TString* luaS_newlstr(lua_State* L, const char* str, size_t l); // interned
LUAI_FUNC void luaS_free(lua_State* L, TString* ts, struct lua_Page* page);

LUAI_FUNC TString* luaS_bufstart(lua_State* L, size_t size);
LUAI_FUNC TString* luaS_buffinish(lua_State* L, TString* ts);

// NEOC: a string that is a value and not (yet) a key
LUAI_FUNC TString* luaS_newlstrlazy(lua_State* L, const char* str, size_t l);
// NEOC: the interned string with the content of `ts`: `ts` itself, unless there is one already
LUAI_FUNC TString* luaS_intern(lua_State* L, TString* ts);
LUAI_FUNC bool luaS_equalslow(const TString* a, const TString* b);
LUAI_FUNC void luaS_resizerecent(lua_State* L, uint32_t newsize);
LUAI_FUNC void luaS_shrinkrecent(lua_State* L);
LUAI_FUNC size_t luaS_cleanrecent(global_State* g, size_t limit);

// NEOC: two strings that are both interned are equal only if they are the same object
#define luaS_equal(a, b) ((a) == (b) || (!((a)->strflags & (b)->strflags & STRINTERNED) && luaS_equalslow(a, b)))

static inline unsigned int luaS_gethash(TString* ts)
{
    if (!(ts->strflags & STRHASHED))
    {
        ts->hash = luaS_hash(ts->data, ts->len);
        ts->strflags |= STRHASHED;
    }
    return ts->hash;
}
