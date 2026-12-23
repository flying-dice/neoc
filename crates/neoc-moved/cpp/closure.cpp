// What Luau's C API does not say of a function: which of its captured variables may still change, and its place in the
// chunk it was compiled in; and a function made from such a place.
#include "lua.h"
#include "lobject.h"
#include "lstate.h"
#include "lfunc.h"
#include "lgc.h"

static const Closure* closure(lua_State* L, int index)
{
    return lua_isfunction(L, index) ? static_cast<const Closure*>(lua_topointer(L, index)) : nullptr;
}

static Proto* find(Proto* p, int id)
{
    if (p->bytecodeid == id)
        return p;
    for (int i = 0; i < p->sizep; ++i)
        if (Proto* found = find(p->p[i], id))
            return found;
    return nullptr;
}

// The function's place in its chunk, or -1 for one that is not written in Luau.
extern "C" int neoc_closure_place(lua_State* L, int index)
{
    const Closure* c = closure(L, index);
    return c && !c->isC ? c->l.p->bytecodeid : -1;
}

extern "C" int neoc_closure_captures(lua_State* L, int index)
{
    const Closure* c = closure(L, index);
    return c ? c->nupvalues : 0;
}

// Whether the captured variable `n`, from 1, is one that is assigned again somewhere: the function has the variable and
// not only its value.
extern "C" int neoc_closure_varies(lua_State* L, int index, int n)
{
    const Closure* c = closure(L, index);
    return c && !c->isC && n >= 1 && n <= c->nupvalues && ttisupval(&c->l.uprefs[n - 1]);
}

// The captured variable `n`, from 1, of a function that has the variable (`neoc_closure_varies`): the same for every
// function that has it.
extern "C" const void* neoc_closure_variable(lua_State* L, int index, int n)
{
    return &closure(L, index)->l.uprefs[n - 1].value.gc->uv;
}

// Gives the function at `to` the variable `m` of the function at `from` as its variable `n`.
extern "C" void neoc_closure_join(lua_State* L, int to, int n, int from, int m)
{
    Closure* c = const_cast<Closure*>(closure(L, to));
    const Closure* has = closure(L, from);
    setobj(L, &c->l.uprefs[n - 1], &has->l.uprefs[m - 1]);
    luaC_barrier(L, c, &c->l.uprefs[n - 1]);
}

// Pushes the function at `place` of the chunk whose main function is at `index`, with nothing captured yet; or nothing.
extern "C" int neoc_closure_make(lua_State* L, int index, int place)
{
    const Closure* c = closure(L, index);
    Proto* p = c && !c->isC ? find(c->l.p, place) : nullptr;
    if (!p)
        return 0;
    luaC_checkGC(L);
    luaC_threadbarrier(L);
    Closure* made = luaF_newLclosure(L, p->nups, c->env, p);
    setclvalue(L, L->top, made);
    L->top++;
    return 1;
}
