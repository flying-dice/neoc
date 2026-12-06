//! A serde `Deserializer`'s values pushed straight onto the Lua stack, with no tree in between.

use std::ffi::c_int;
use std::fmt;

use ::serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use mlua::ffi::{self, lua_State};

use super::{Null, Options};

/// Builds one value with `read`, which hands the [`Push`] to the format's deserializer (`push.value(&mut de)`) and
/// may check what follows (`serde_json`'s `de.end()`). The inner error is why the input cannot be read; the outer one
/// is Lua itself failing (out of memory), which raises.
///
/// `lua` is the state the module function was called with; inside an mlua-ir function that is its `lua: &Lua`.
pub fn decode(
    lua: &mlua::Lua,
    options: &Options,
    read: impl FnOnce(Push) -> Result<(), String>,
) -> mlua::Result<Result<mlua::Value, String>> {
    let mut failure = None;
    // SAFETY: the closure pushes plain values on its own frame and leaves exactly the value read, or nothing when the
    // input cannot be read.
    let built = unsafe {
        lua.exec_raw::<mlua::Value>((), |state| {
            let base = ffi::lua_gettop(state);
            crate::push_array_metatable(state);
            let push = Push { state, depth: 0, marker: ffi::lua_gettop(state), options };
            match read(push).and_then(|()| push.one(base)) {
                Ok(()) => ffi::lua_remove(state, -2), // the array marker, below the value
                Err(reason) => {
                    ffi::lua_settop(state, base);
                    failure = Some(reason);
                }
            }
        })
    };
    built.map(|value| failure.map_or(Ok(value), Err))
}

/// Pushes one value onto the Lua stack as a serde `DeserializeSeed`: what [`decode`] hands its `read`.
#[derive(Clone, Copy)]
pub struct Push<'a> {
    state: *mut lua_State,
    depth: usize,
    /// Where the array marker sits on the stack.
    marker: c_int,
    options: &'a Options,
}

impl<'de> Push<'_> {
    /// Reads one value from `deserializer` onto the stack, its error as text.
    pub fn value<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), String> {
        self.deserialize(deserializer).map_err(|e| e.to_string())
    }
}

impl Push<'_> {
    /// Whether `read` left exactly one value above the marker.
    fn one(self, base: c_int) -> Result<(), String> {
        // SAFETY: state is the running Lua state.
        match unsafe { ffi::lua_gettop(self.state) } - base {
            2 => Ok(()),
            _ => Err("the reader did not read exactly one value".into()),
        }
    }

    /// The seed for a member of this container, with room for it and its key on the stack. Not generic over the
    /// format's error type, so every caller shares one copy.
    fn nested(self) -> Result<Self, String> {
        let limit = self.options.max_depth;
        if self.depth >= limit {
            return Err(format!("input nests deeper than {limit} levels"));
        }
        // SAFETY: state is the running Lua state. Bounded nesting keeps the walk far inside Luau's stack, so growing
        // it cannot fail.
        let grown = unsafe { ffi::lua_checkstack(self.state, 3) };
        debug_assert!(grown != 0, "{limit} levels of 3 slots fit in Luau's stack");
        Ok(Push { depth: self.depth + 1, ..self })
    }

    fn push_bytes(self, bytes: &[u8]) {
        // SAFETY: lua_pushlstring_ copies the bytes.
        unsafe { ffi::lua_pushlstring_(self.state, bytes.as_ptr().cast(), bytes.len()) }
    }

    fn push_number(self, n: f64) {
        // SAFETY: state is the running Lua state, with room for one value.
        unsafe { ffi::lua_pushnumber(self.state, n) }
    }

    fn push_null(self) -> Result<(), String> {
        match self.options.null {
            Null::Sentinel => {
                // SAFETY: state is the running Lua state, with room for one value.
                unsafe { ffi::lua_pushlightuserdata(self.state, std::ptr::null_mut()) };
                Ok(())
            }
            Null::Refuse => Err("cannot decode null: the format's values have none here".into()),
        }
    }
}

impl<'de> DeserializeSeed<'de> for Push<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }
}

// SAFETY (all methods): the state is the running Lua state, and `nested` reserved the slots used.
impl<'de> Visitor<'de> for Push<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a value Lua can hold")
    }

    fn visit_bool<E: de::Error>(self, v: bool) -> Result<(), E> {
        unsafe { ffi::lua_pushboolean(self.state, c_int::from(v)) };
        Ok(())
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<(), E> {
        self.push_number(v as f64);
        Ok(())
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<(), E> {
        self.push_number(v as f64);
        Ok(())
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> Result<(), E> {
        self.push_number(v);
        Ok(())
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<(), E> {
        self.push_bytes(v.as_bytes());
        Ok(())
    }

    fn visit_bytes<E: de::Error>(self, v: &[u8]) -> Result<(), E> {
        self.push_bytes(v);
        Ok(())
    }

    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        self.push_null().map_err(E::custom)
    }

    fn visit_none<E: de::Error>(self) -> Result<(), E> {
        self.visit_unit()
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let member = self.nested().map_err(de::Error::custom)?;
        let hint = seq.size_hint().unwrap_or(0).min(1 << 16) as c_int;
        unsafe {
            ffi::lua_createtable(self.state, hint, 0);
            ffi::lua_pushvalue(self.state, self.marker);
            ffi::lua_setmetatable(self.state, -2);
        }
        let mut index: c_int = 0;
        while seq.next_element_seed(member)?.is_some() {
            index += 1;
            unsafe { ffi::lua_rawseti_(self.state, -2, index) };
        }
        Ok(())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let member = self.nested().map_err(de::Error::custom)?;
        let hint = map.size_hint().unwrap_or(0).min(1 << 16) as c_int;
        unsafe { ffi::lua_createtable(self.state, 0, hint) };
        while map.next_key_seed(Key(member))?.is_some() {
            map.next_value_seed(member)?;
            unsafe { ffi::lua_rawset(self.state, -3) };
        }
        Ok(())
    }
}

/// A map key: a string, a number other than NaN, or a boolean, which are what a Lua table can be keyed by and what
/// a script can index with.
struct Key<'a>(Push<'a>);

impl<'de> DeserializeSeed<'de> for Key<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Key<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a string, number or boolean key")
    }

    fn visit_bool<E: de::Error>(self, v: bool) -> Result<(), E> {
        self.0.visit_bool(v)
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<(), E> {
        self.0.visit_i64(v)
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<(), E> {
        self.0.visit_u64(v)
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> Result<(), E> {
        if v.is_nan() {
            return Err(E::custom("cannot decode NaN as a key"));
        }
        self.0.visit_f64(v)
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<(), E> {
        self.0.visit_str(v)
    }

    fn visit_bytes<E: de::Error>(self, v: &[u8]) -> Result<(), E> {
        self.0.visit_bytes(v)
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }
}
