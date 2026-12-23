//! A value where Luau has it: an argument on the stack of the call at work, and the place for a result.
//!
//! A module that writes its functions as Luau's own C functions reads and gives plain values without making an mlua
//! [`Value`] of each. The types that gain by it say how ([`FromLuaArg::from_place`], [`IntoLuaRet::put`]); every other goes
//! by its [`Value`] as before.
#![allow(unsafe_code)]

use std::ffi::c_int;

use mlua::{Lua, Value, ffi};

/// An argument of the call at work.
pub struct Place<'a> {
    pub lua: &'a Lua,
    state: *mut ffi::lua_State,
    index: c_int,
}

impl<'a> Place<'a> {
    /// # Safety
    /// `state` is the running coroutine, and the one `lua` works on. `index` is an index counted from the bottom of its
    /// stack, at or below the top for as long as this is used.
    #[inline]
    pub unsafe fn new(lua: &'a Lua, state: *mut ffi::lua_State, index: c_int) -> Self {
        Self { lua, state, index }
    }

    /// For what is Luau's own: the coroutine, and where on its stack this is.
    #[inline]
    pub fn with<R>(&self, f: impl FnOnce(*mut ffi::lua_State, c_int) -> R) -> R {
        f(self.state, self.index)
    }

    /// Luau's number for the type of the value.
    #[inline]
    pub fn kind(&self) -> c_int {
        // SAFETY: the index is on the stack.
        unsafe { ffi::lua_type(self.state, self.index) }
    }

    #[inline]
    pub fn number(&self) -> Option<f64> {
        // SAFETY: as in `kind`; of a number this only reads it.
        (self.kind() == ffi::LUA_TNUMBER).then(|| unsafe { ffi::lua_tonumberx(self.state, self.index, std::ptr::null_mut()) })
    }

    #[inline]
    pub fn boolean(&self) -> Option<bool> {
        // SAFETY: as in `kind`.
        (self.kind() == ffi::LUA_TBOOLEAN).then(|| unsafe { ffi::lua_toboolean(self.state, self.index) != 0 })
    }

    /// The bytes of a string. The stack holds it, so it is there for as long as this is.
    #[inline]
    pub fn string(&self) -> Option<&[u8]> {
        if self.kind() != ffi::LUA_TSTRING {
            return None;
        }
        let mut len = 0;
        // SAFETY: as in `kind`; a string is not converted, and gives a pointer to `len` bytes that never change.
        Some(unsafe {
            let at = ffi::lua_tolstring(self.state, self.index, &raw mut len);
            std::slice::from_raw_parts(at.cast(), len)
        })
    }

    /// The value as mlua has it.
    pub fn value(&self) -> Value {
        // SAFETY: one value is pushed, and popped; Luau keeps room for a few in every C function.
        self.lua.exec_raw_lua(|raw| unsafe {
            ffi::lua_pushvalue(self.state, self.index);
            raw.pop_value()
        })
    }
}

/// Where a result goes: on top of the stack of the call at work.
pub struct Out<'a> {
    pub lua: &'a Lua,
    /// The call, as errors name it.
    pub op: &'static str,
    state: *mut ffi::lua_State,
    /// Whether Luau may be asked for memory directly: it has no limit that it could meet.
    free: bool,
}

impl<'a> Out<'a> {
    /// # Safety
    /// `state` is the running coroutine, and the one `lua` works on, with room for what is put.
    #[inline]
    pub unsafe fn new(lua: &'a Lua, op: &'static str, state: *mut ffi::lua_State, free: bool) -> Self {
        Self { lua, op, state, free }
    }

    pub fn nil(&self) {
        // SAFETY: there is room, as `new` was told; so for all below.
        unsafe { ffi::lua_pushnil(self.state) }
    }

    #[inline]
    pub fn number(&self, n: f64) {
        // SAFETY: as in `nil`.
        unsafe { ffi::lua_pushnumber(self.state, n) }
    }

    #[inline]
    pub fn boolean(&self, b: bool) {
        // SAFETY: as in `nil`.
        unsafe { ffi::lua_pushboolean(self.state, c_int::from(b)) }
    }

    /// The coroutine whose stack it is, and whether it may be asked for memory directly.
    #[inline]
    pub fn state(&self) -> (*mut ffi::lua_State, bool) {
        (self.state, self.free)
    }

    /// # Errors
    /// Out of memory.
    #[inline]
    pub fn string(&self, s: &[u8]) -> mlua::Result<()> {
        if !self.free {
            return self.value(&Value::String(self.lua.create_string(s)?));
        }
        // SAFETY: as in `nil`; Luau copies the bytes, and has no limit to raise an error for.
        unsafe { ffi::lua_pushlstring_(self.state, s.as_ptr().cast(), s.len()) };
        Ok(())
    }

    /// # Errors
    /// Out of memory.
    pub fn value(&self, v: &Value) -> mlua::Result<()> {
        // SAFETY: as in `nil`.
        self.lua.exec_raw_lua(|raw| unsafe { raw.push_value(v) })
    }
}
