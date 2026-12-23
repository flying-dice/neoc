//! [`IntoReturn`]: what a Rust function's return type is to a script.
//!
//! | Rust return | A script gets |
//! | --- | --- |
//! | `()` | nothing |
//! | `T` | `T` |
//! | `(A, B)` | `A, B` |
//! | `Result<T, E>` (`E: LuaError`) | `(T?, E?)`: an expected failure is a returned value |
//! | `Result<T, Raise<E>>` | `T`; an expected failure is raised as `E` |

use mlua::{IntoLuaMulti, Lua, Value};

use crate::convert::IntoLuaRet;
use crate::error::{LuaError, Raise, raised};
use crate::ir::{Returns, Ty};
use crate::place::Out;
use crate::registry::Registry;
use crate::shape::Shape;

pub trait IntoReturn: Sized {
    fn returns(reg: &mut Registry) -> Returns;

    /// What the call raises when it fails expectedly.
    fn raises(_reg: &mut Registry) -> Option<Ty> {
        None
    }

    /// What mlua pushes: one type for each number of values, so that a call needs no list of them.
    type Out: IntoLuaMulti;

    fn into_return(self, lua: &Lua, op: &'static str) -> mlua::Result<Self::Out>;

    /// Puts what a script gets on the stack, and says how many values that is.
    ///
    /// # Errors
    /// As `into_return`.
    fn put_all(self, out: &Out<'_>) -> mlua::Result<i32>;
}

impl IntoReturn for () {
    type Out = ();

    fn returns(_: &mut Registry) -> Returns {
        Returns::None
    }
    fn into_return(self, _: &Lua, _: &'static str) -> mlua::Result<Self::Out> {
        Ok(())
    }
    #[inline]
    fn put_all(self, _: &Out<'_>) -> mlua::Result<i32> {
        Ok(0)
    }
}

impl<T: Shape + IntoLuaRet> IntoReturn for T {
    type Out = Value;

    fn returns(reg: &mut Registry) -> Returns {
        Returns::One { ty: T::shape(reg) }
    }
    fn into_return(self, lua: &Lua, op: &'static str) -> mlua::Result<Self::Out> {
        self.into_lua_ret(lua, op)
    }
    #[inline]
    fn put_all(self, out: &Out<'_>) -> mlua::Result<i32> {
        self.put(out)?;
        Ok(1)
    }
}

macro_rules! one {
    ($t:ident) => {
        Value
    };
}

macro_rules! tuple_return {
    ($($t:ident),+) => {
        impl<$($t: Shape + IntoLuaRet),+> IntoReturn for ($($t,)+) {
            type Out = ($(one!($t),)+);

            fn returns(reg: &mut Registry) -> Returns {
                Returns::Many { tys: vec![$($t::shape(reg)),+] }
            }
            #[allow(non_snake_case)]
            fn into_return(self, lua: &Lua, op: &'static str) -> mlua::Result<Self::Out> {
                let ($($t,)+) = self;
                Ok(($($t.into_lua_ret(lua, op)?,)+))
            }
            #[allow(non_snake_case)]
            fn put_all(self, out: &Out<'_>) -> mlua::Result<i32> {
                let ($($t,)+) = self;
                Ok(0 $(+ { $t.put(out)?; 1 })+)
            }
        }
    };
}
tuple_return!(A, B);
tuple_return!(A, B, C);

impl<T: Shape + IntoLuaRet, E: LuaError> IntoReturn for Result<T, E> {
    type Out = (Value, Value);

    fn returns(reg: &mut Registry) -> Returns {
        Returns::Fallible { ok: T::shape(reg), err: E::shape(reg) }
    }
    fn into_return(self, lua: &Lua, op: &'static str) -> mlua::Result<Self::Out> {
        Ok(match self {
            Ok(v) => (v.into_lua_ret(lua, op)?, Value::Nil),
            Err(e) => (Value::Nil, e.into_lua_ret(lua, op)?),
        })
    }
    fn put_all(self, out: &Out<'_>) -> mlua::Result<i32> {
        match self {
            Ok(v) => {
                v.put(out)?;
                out.nil();
            }
            Err(e) => {
                out.nil();
                e.put(out)?;
            }
        }
        Ok(2)
    }
}

/// A call that succeeds with nothing to say returns `true` (so `assert(call())` reads naturally).
impl<E: LuaError> IntoReturn for Result<(), E> {
    type Out = (Value, Value);

    fn returns(reg: &mut Registry) -> Returns {
        Returns::Fallible { ok: Ty::Boolean, err: E::shape(reg) }
    }
    fn into_return(self, lua: &Lua, op: &'static str) -> mlua::Result<Self::Out> {
        Ok(match self {
            Ok(()) => (Value::Boolean(true), Value::Nil),
            Err(e) => (Value::Nil, e.into_lua_ret(lua, op)?),
        })
    }
    fn put_all(self, out: &Out<'_>) -> mlua::Result<i32> {
        match self {
            Ok(()) => {
                out.boolean(true);
                out.nil();
            }
            Err(e) => {
                out.nil();
                e.put(out)?;
            }
        }
        Ok(2)
    }
}

impl<T: IntoReturn, E: LuaError> IntoReturn for Result<T, Raise<E>> {
    type Out = T::Out;

    fn returns(reg: &mut Registry) -> Returns {
        T::returns(reg)
    }
    fn raises(reg: &mut Registry) -> Option<Ty> {
        Some(E::shape(reg))
    }
    fn into_return(self, lua: &Lua, op: &'static str) -> mlua::Result<Self::Out> {
        match self {
            Ok(v) => v.into_return(lua, op),
            Err(Raise(e)) => Err(raised(&e, op)),
        }
    }
    fn put_all(self, out: &Out<'_>) -> mlua::Result<i32> {
        match self {
            Ok(v) => v.put_all(out),
            Err(Raise(e)) => Err(raised(&e, out.op)),
        }
    }
}

/// An error from Lua itself (a callback that raised) passes through: it is raised again, unchanged.
impl<T: IntoReturn> IntoReturn for Result<T, mlua::Error> {
    type Out = T::Out;

    fn returns(reg: &mut Registry) -> Returns {
        T::returns(reg)
    }
    fn raises(reg: &mut Registry) -> Option<Ty> {
        T::raises(reg)
    }
    fn into_return(self, lua: &Lua, op: &'static str) -> mlua::Result<Self::Out> {
        self.and_then(|v| v.into_return(lua, op))
    }
    fn put_all(self, out: &Out<'_>) -> mlua::Result<i32> {
        self?.put_all(out)
    }
}
