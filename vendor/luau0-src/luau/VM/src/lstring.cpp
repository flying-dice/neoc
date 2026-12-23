// This file is part of the Luau programming language and is licensed under MIT License; see LICENSE.txt for details
// This code is based on Lua 5.x implementation licensed under MIT License; see lua_LICENSE.txt for details
#include "lstring.h"

#include "ldo.h"
#include "lgc.h"
#include "lmem.h"

#include <string.h>

unsigned int luaS_hash(const char* str, size_t len)
{
    // Note that this hashing algorithm is replicated in BytecodeBuilder.cpp, BytecodeBuilder::getStringHash
    unsigned int a = 0, b = 0;
    unsigned int h = unsigned(len);

    // hash prefix in 12b chunks (using aligned reads) with ARX based hash (LuaJIT v2.1, lookup3)
    // note that we stop at length<32 to maintain compatibility with Lua 5.1
    while (len >= 32)
    {
#define rol(x, s) ((x >> s) | (x << (32 - s)))
#define mix(u, v, w) a ^= h, a -= rol(h, u), b ^= a, b -= rol(a, v), h ^= b, h -= rol(b, w)

        // should compile into fast unaligned reads
        uint32_t block[3];
        memcpy(block, str, 12);

        a += block[0];
        b += block[1];
        h += block[2];
        mix(14, 11, 25);
        str += 12;
        len -= 12;

#undef mix
#undef rol
    }

    // original Lua 5.1 hash for compatibility (exact match when len<32)
    for (size_t i = len; i > 0; --i)
        h ^= (h << 5) + (h >> 2) + (uint8_t)str[i - 1];

    return h;
}

void luaS_resize(lua_State* L, int newsize)
{
    TString** newhash = luaM_newarray(L, newsize, TString*, 0);
    stringtable* tb = &L->global->strt;
    for (int i = 0; i < newsize; i++)
        newhash[i] = NULL;
    // rehash
    for (int i = 0; i < tb->size; i++)
    {
        TString* p = tb->hash[i];
        while (p)
        {                            // for each node in the list
            TString* next = p->next; // save next
            unsigned int h = p->hash;
            int h1 = lmod(h, newsize); // new position
            LUAU_ASSERT(cast_int(h % newsize) == lmod(h, newsize));
            p->next = newhash[h1]; // chain it
            newhash[h1] = p;
            p = next;
        }
    }
    luaM_freearray(L, tb->hash, tb->size, TString*, 0);
    tb->size = newsize;
    tb->hash = newhash;
}

// NEOC: from here, strings that are not interned. Luau interned each string it made: with many alive that is several waits
// for memory for each new one, to look for it, chain it, and take it out again when it dies. Here only a table's keys and
// constants are interned (luaS_intern). So that values which repeat still share one object, a new string of up to
// LUA_RECENTLENGTH bytes is looked for among the recent ones first: a small set-associative cache that says of a string,
// without touching it, that it is certainly another. It does not keep its strings alive: the collector takes out those that
// are dead before it frees the first (luaS_cleanrecent); until then one that is asked for lives on, as an interned one does.
// Its size goes by how much was pushed out of it, up to LUA_MAXRECENT, and further only where most strings are found.
static_assert(sizeof(void*) <= sizeof(uint64_t), "an address goes below 16 bits of the hash");
static const uint64_t kRecentBelowTag = (1ull << 48) - 1;
static const uint64_t kRecentKept = 1; // it was found here, or is a key: it is pushed out after those that were neither
static const int kRecentTagShift = 6; // the 64 sets there are at least take 6 bits of the hash, the tag the 16 after them

static LUAU_FORCEINLINE uint32_t recenthash(const char* str, size_t l)
{
    const uint64_t k = 0x9e3779b97f4a7c15ull;
    uint64_t h = l * k, w = 0;
    if (l >= 8)
    {
        for (size_t i = 8; i < l; i += 8)
        {
            memcpy(&w, str + i - 8, 8);
            h = (h ^ w) * k;
            h ^= h >> 32;
        }
        memcpy(&w, str + l - 8, 8);
    }
    else if (l >= 4)
    {
        uint32_t a, b;
        memcpy(&a, str, 4);
        memcpy(&b, str + l - 4, 4);
        w = a | uint64_t(b) << 32;
    }
    else if (l > 0)
        w = uint8_t(str[0]) | uint8_t(str[l / 2]) << 8 | uint8_t(str[l - 1]) << 16;
    h = (h ^ w) * k;
    return uint32_t(h >> 32) ^ uint32_t(h >> 57);
}

// memcpy and memcmp for lengths of up to LUA_RECENTLENGTH, for which a call takes as long as the work
static LUAU_FORCEINLINE void copyshort(char* to, const char* from, size_t l)
{
    if (l >= 8)
    {
        for (size_t i = 8; i < l; i += 8)
            memcpy(to + i - 8, from + i - 8, 8);
        memcpy(to + l - 8, from + l - 8, 8);
    }
    else if (l >= 4)
    {
        memcpy(to, from, 4);
        memcpy(to + l - 4, from + l - 4, 4);
    }
    else
    {
        for (size_t i = 0; i < l; i++)
            to[i] = from[i];
    }
}

static LUAU_FORCEINLINE bool equalshort(const char* a, const char* b, size_t l)
{
    if (l >= 8)
    {
        uint64_t x, y;
        for (size_t i = 8; i < l; i += 8)
        {
            memcpy(&x, a + i - 8, 8);
            memcpy(&y, b + i - 8, 8);
            if (x != y)
                return false;
        }
        memcpy(&x, a + l - 8, 8);
        memcpy(&y, b + l - 8, 8);
        return x == y;
    }
    for (size_t i = 0; i < l; i++)
        if (a[i] != b[i])
            return false;
    return true;
}

static LUAU_FORCEINLINE uint64_t* recentset(const recentstrings& r, uint32_t h)
{
    return r.slots + (h & (r.size / LUA_RECENTWAYS - 1)) * LUA_RECENTWAYS;
}

static LUAU_FORCEINLINE TString* recentstring(uint64_t slot)
{
    return reinterpret_cast<TString*>(uintptr_t(slot & kRecentBelowTag & ~kRecentKept));
}

static LUAU_FORCEINLINE uint64_t recenttag(uint32_t h)
{
    return uint64_t((h >> kRecentTagShift) & 0xffff) << 48;
}

static LUAU_FORCEINLINE void putrecent(recentstrings& r, TString* ts, uint32_t h)
{
    if (uint64_t(uintptr_t(ts)) & ~kRecentBelowTag)
        return; // no room for the tag; the systems there are do not give such an address unless asked
    uint64_t* set = recentset(r, h);
    int out = LUA_RECENTWAYS - 1;
    while (out >= 0 && (set[out] & kRecentKept))
        out--;
    if (out < 0) // all are to be kept: the oldest goes, and the others are from now on as any
    {
        out = LUA_RECENTWAYS - 1;
        for (int i = 0; i < out; i++)
            set[i] &= ~kRecentKept;
    }
    r.evicted += set[out] != 0;
    for (int i = out; i > 0; i--)
        set[i] = set[i - 1];
    set[0] = uint64_t(uintptr_t(ts)) | recenttag(h);
}

// `ts` was asked for as a key: the next string with its content had better be `interned`, for which an address will do
static void keeprecent(recentstrings& r, const TString* ts, TString* interned)
{
    if (ts->len > LUA_RECENTLENGTH)
        return;
    uint32_t h = recenthash(ts->data, ts->len);
    uint64_t* set = recentset(r, h);
    for (int i = 0; i < LUA_RECENTWAYS; i++)
        if (recentstring(set[i]) == ts)
            set[i] = uint64_t(uintptr_t(interned)) | recenttag(h) | kRecentKept;
}

size_t luaS_cleanrecent(global_State* g, size_t limit)
{
    recentstrings& r = g->recent;
    size_t cost = 0;
    for (; r.cleaned < r.size && cost < limit; r.cleaned += LUA_RECENTWAYS)
    {
        uint64_t* set = r.slots + r.cleaned;
        int kept = 0;
        for (int i = 0; i < LUA_RECENTWAYS; i++)
        {
            uint64_t s = set[i];
            set[i] = 0;
            if (s && !isdead(g, obj2gco(recentstring(s))))
                set[kept++] = s;
        }
        cost += LUA_RECENTWAYS * sizeof(TString);
    }
    return cost;
}

void luaS_resizerecent(lua_State* L, uint32_t newsize)
{
    recentstrings* r = &L->global->recent;
    recentstrings to = {luaM_newarray(L, newsize, uint64_t, 0), newsize, 0, 0, 0};
    memset(to.slots, 0, newsize * sizeof(uint64_t));
    for (uint32_t i = r->size; i-- > 0;) // in each set the latest come last
    {
        if (uint64_t s = r->slots[i])
        {
            // the hash as far as it matters: from the tag, and what is below it from the place
            uint32_t h = uint32_t(s >> 48) << kRecentTagShift | ((i / LUA_RECENTWAYS) & ((1 << kRecentTagShift) - 1));
            uint64_t* set = recentset(to, h);
            for (int j = LUA_RECENTWAYS - 1; j > 0; j--)
                set[j] = set[j - 1];
            set[0] = s;
        }
    }
    luaM_freearray(L, r->slots, r->size, uint64_t, 0);
    *r = to;
}

static void resizerecentprotected(lua_State* L, uint32_t newsize)
{
    // without memory for it, it stays as it is
    int status = luaD_rawrunprotected(
        L,
        [](lua_State* L, void* ud)
        {
            luaS_resizerecent(L, *static_cast<uint32_t*>(ud));
        },
        &newsize
    );
    LUAU_ASSERT(status == LUA_OK || status == LUA_ERRMEM);
}

static LUAU_NOINLINE void growrecent(lua_State* L)
{
    recentstrings* r = &L->global->recent;
    uint32_t newsize = r->size * 4;
    bool useful = newsize <= LUA_MAXRECENT || (r->hits > r->evicted && newsize <= (1u << 22));
    r->hits = r->evicted = 0;
    if (useful && newsize * sizeof(uint64_t) <= L->global->totalbytes / 8)
        resizerecentprotected(L, newsize);
}

void luaS_shrinkrecent(lua_State* L)
{
    recentstrings* r = &L->global->recent;
    uint32_t newsize = r->size;
    while (newsize > LUA_MINRECENT && newsize * sizeof(uint64_t) > L->global->totalbytes / 4)
        newsize /= 2;
    if (newsize != r->size)
        resizerecentprotected(L, newsize);
}

TString* luaS_newlstrlazy(lua_State* L, const char* str, size_t l)
{
    if (l > LUA_RECENTLENGTH)
    {
        TString* ts = luaS_bufstart(L, l);
        memcpy(ts->data, str, l);
        ts->data[l] = '\0'; // ending 0
        return ts;
    }

    recentstrings& r = L->global->recent;
    const uint32_t h = recenthash(str, l);
    const uint64_t tag = recenttag(h);
    uint64_t* set = recentset(r, h);
    for (int i = 0; i < LUA_RECENTWAYS; i++)
    {
        // the tag is the same, and the slot is not empty: 0 is not below 2^48 - 1 once 1 is taken from it
        if (((set[i] ^ tag) - 1) < kRecentBelowTag)
        {
            TString* ts = recentstring(set[i]);
            if (ts->len == l && equalshort(ts->data, str, l))
            {
                // string may be dead
                if (isdead(L->global, obj2gco(ts)))
                    changewhite(obj2gco(ts));
                set[i] |= kRecentKept;
                r.hits++;
                return ts;
            }
        }
    }

    if (r.evicted > r.size / 4)
        growrecent(L);

    TString* ts = luaS_bufstart(L, l);
    copyshort(ts->data, str, l);
    ts->data[l] = '\0'; // ending 0
    putrecent(r, ts, h);
    return ts;
}

bool luaS_equalslow(const TString* a, const TString* b)
{
    if (a->len != b->len || ((a->strflags & b->strflags & STRHASHED) && a->hash != b->hash))
        return false;
    return memcmp(a->data, b->data, a->len) == 0;
}

static TString* newlstr(lua_State* L, const char* str, size_t l, unsigned int h)
{
    if (l > MAXSSIZE)
        luaM_toobig(L);

    TString* ts = luaM_newgco(L, TString, sizestring(l), L->activememcat, LUA_TSTRING);
    luaC_init(L, ts, LUA_TSTRING);
    ts->strflags = STRINTERNED | STRHASHED; // NEOC
    ts->atom = ATOM_UNDEF;
    ts->hash = h;
    ts->len = unsigned(l);

    memcpy(ts->data, str, l);
    ts->data[l] = '\0'; // ending 0

    stringtable* tb = &L->global->strt;
    h = lmod(h, tb->size);
    ts->next = tb->hash[h]; // chain new entry
    tb->hash[h] = ts;

    tb->nuse++;

    if (l <= LUA_RECENTLENGTH && L->global->recent.slots) // NEOC: a value that is equal to a constant is better the constant
        putrecent(L->global->recent, ts, recenthash(str, l));

    if (tb->nuse > cast_to(uint32_t, tb->size) && tb->size <= INT_MAX / 2)
        luaS_resize(L, tb->size * 2); // too crowded

    return ts;
}

TString* luaS_bufstart(lua_State* L, size_t size)
{
    if (size > MAXSSIZE)
        luaM_toobig(L);

    TString* ts = luaM_newgco(L, TString, sizestring(size), L->activememcat, LUA_TSTRING);
    luaC_init(L, ts, LUA_TSTRING);
    ts->strflags = 0; // NEOC
    ts->atom = ATOM_UNDEF;
    ts->hash = 0;
    ts->len = unsigned(size);

    ts->next = NULL;

    return ts;
}

TString* luaS_buffinish(lua_State* L, TString* ts)
{
    ts->data[ts->len] = '\0'; // ending 0
    return ts;                // NEOC: before, what luaS_intern does
}

TString* luaS_intern(lua_State* L, TString* ts)
{
    if (ts->strflags & STRINTERNED)
        return ts;

    unsigned int h = luaS_gethash(ts);
    stringtable* tb = &L->global->strt;
    int bucket = lmod(h, tb->size);

    // search if we already have this string in the hash table
    for (TString* el = tb->hash[bucket]; el != NULL; el = el->next)
    {
        if (el->len == ts->len && memcmp(el->data, ts->data, ts->len) == 0)
        {
            // string may be dead
            if (isdead(L->global, obj2gco(el)))
                changewhite(obj2gco(el));

            keeprecent(L->global->recent, ts, el);
            return el;
        }
    }

    LUAU_ASSERT(ts->next == NULL);

    keeprecent(L->global->recent, ts, ts);
    ts->strflags |= STRINTERNED;
    ts->next = tb->hash[bucket]; // chain new entry
    tb->hash[bucket] = ts;

    tb->nuse++;
    if (tb->nuse > cast_to(uint32_t, tb->size) && tb->size <= INT_MAX / 2)
        luaS_resize(L, tb->size * 2); // too crowded

    return ts;
}

TString* luaS_newlstr(lua_State* L, const char* str, size_t l)
{
    unsigned int h = luaS_hash(str, l);
    for (TString* el = L->global->strt.hash[lmod(h, L->global->strt.size)]; el != NULL; el = el->next)
    {
        if (el->len == l && (memcmp(str, getstr(el), l) == 0))
        {
            // string may be dead
            if (isdead(L->global, obj2gco(el)))
                changewhite(obj2gco(el));
            return el;
        }
    }
    return newlstr(L, str, l, h); // not found
}

static bool unlinkstr(lua_State* L, TString* ts)
{
    global_State* g = L->global;

    TString** p = &g->strt.hash[lmod(ts->hash, g->strt.size)];

    while (TString* curr = *p)
    {
        if (curr == ts)
        {
            *p = curr->next;
            return true;
        }
        else
        {
            p = &curr->next;
        }
    }

    return false;
}

void luaS_free(lua_State* L, TString* ts, lua_Page* page)
{
    if (ts->strflags & STRINTERNED) // NEOC: before, each string but a buffer that was given up
    {
        bool found = unlinkstr(L, ts);
        LUAU_ASSERT(found);
        (void)found;
        L->global->strt.nuse--;
    }

    luaM_freegco(L, ts, sizestring(ts->len), ts->memcat, page);
}
