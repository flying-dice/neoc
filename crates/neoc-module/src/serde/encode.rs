//! Lua values to a serde `Serializer`, by walking the value where it lies on the Lua stack.

use std::ffi::{CStr, c_int};

use ::serde::ser::{self, Error as _, Serialize, SerializeMap, SerializeSeq, Serializer};
use mlua::ffi::{self, lua_State};

use super::{EmptyTable, NonFinite, Null, NumberKeys, Options};

/// Writes `value` with `write`, which hands the [`Slot`] to the format's serializer (`toml::to_string(slot)`,
/// `simd::to_vec(slot)`) and turns its error into text. The inner error is why the value cannot be written; the
/// outer one is Lua itself failing (out of memory), which raises.
///
/// `lua` is the state the module function was called with; inside an mlua-ir function that is its `lua: &Lua`.
pub fn encode<T>(
    lua: &mlua::Lua,
    value: mlua::Value,
    options: &Options,
    write: impl FnOnce(&Slot) -> Result<T, String>,
) -> mlua::Result<Result<T, String>> {
    let mut written = Err(String::new()); // replaced by the walk, which always runs when Lua does
    // SAFETY: the value is the closure's first argument; the walk pops what it pushes, and the frame is emptied
    // before returning.
    let walked = unsafe {
        lua.exec_raw::<()>(value, |state| {
            written = write(&Slot { state, index: 1, depth: 0, options });
            ffi::lua_settop(state, 0);
        })
    };
    walked.map(|()| written)
}

/// A Lua value where it lies on the stack, as a serde `Serialize`: what [`encode`] hands its `write`.
pub struct Slot<'a> {
    state: *mut lua_State,
    options: &'a Options,
    index: c_int,
    /// How many tables hold it.
    depth: usize,
}

/// The largest integer a Lua number holds exactly; integral numbers up to it are written as integers.
const EXACT: f64 = 9_007_199_254_740_992.0;

impl Slot<'_> {
    /// The value now on top of the stack, one level deeper.
    #[inline]
    fn top(&self) -> Slot<'_> {
        // SAFETY: state is the running Lua state.
        Slot {
            state: self.state,
            index: unsafe { ffi::lua_gettop(self.state) },
            depth: self.depth + 1,
            ..*self
        }
    }

    /// Whether the table carries the array marker, as decoded arrays do.
    #[inline]
    unsafe fn marked_array(&self) -> bool {
        unsafe {
            if ffi::lua_getmetatable(self.state, self.index) == 0 {
                return false;
            }
            crate::push_array_metatable(self.state);
            let marked = ffi::lua_rawequal(self.state, -1, -2) != 0;
            ffi::lua_pop(self.state, 2);
            marked
        }
    }

    /// The length of a table whose keys are exactly 1..n, `Some(0)` for an empty table written as an array, and
    /// `None` for a table written as a map. Stops at the first key that is not a positive integer, so a map costs
    /// one key, not a walk of all of them.
    #[inline]
    unsafe fn array_length(&self) -> Result<Option<usize>, String> {
        unsafe {
            let (mut count, mut max) = (0usize, 0f64);
            ffi::lua_pushnil(self.state);
            while ffi::lua_next(self.state, self.index) != 0 {
                // The type first: lua_tonumber would try to read a string key (an object's) as a number.
                let key = match ffi::lua_type(self.state, -2) {
                    ffi::LUA_TNUMBER => ffi::lua_tonumber(self.state, -2),
                    _ => 0.0,
                };
                if key < 1.0 || key.fract() != 0.0 {
                    ffi::lua_pop(self.state, 2); // the value and the key: the walk ends here
                    return Ok(None);
                }
                count += 1;
                max = max.max(key);
                ffi::lua_pop(self.state, 1);
            }
            match count {
                0 => Ok((self.options.empty_table == EmptyTable::Array || self.marked_array()).then_some(0)),
                n if max as usize == n => Ok(Some(n)),
                _ => Err("cannot encode a sparse array".into()),
            }
        }
    }

    /// The format's null, unless it has none.
    #[inline]
    fn null(&self) -> Result<(), String> {
        match self.options.null {
            Null::Sentinel => Ok(()),
            Null::Refuse => Err("cannot encode null: the format has none".into()),
        }
    }
}

// SAFETY (all of Serialize): the slot is a live index of the running state, the stack is checked before each push,
// and every push is popped before returning on success. On failure the caller resets the stack.
impl Serialize for Slot<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let state = self.state;
        unsafe {
            match ffi::lua_type(state, self.index) {
                ffi::LUA_TNIL => {
                    self.null().map_err(S::Error::custom).and_then(|()| serializer.serialize_unit())
                }
                ffi::LUA_TBOOLEAN => serializer.serialize_bool(ffi::lua_toboolean(state, self.index) != 0),
                ffi::LUA_TNUMBER => {
                    number(serializer, ffi::lua_tonumber(state, self.index), self.options.non_finite)
                }
                ffi::LUA_TSTRING => serializer.serialize_str(text(state, self.index)?),
                ffi::LUA_TLIGHTUSERDATA if ffi::lua_touserdata(state, self.index).is_null() => {
                    self.null().map_err(S::Error::custom).and_then(|()| serializer.serialize_unit())
                }
                ffi::LUA_TTABLE => self.table(serializer),
                kind => Err(S::Error::custom(format_args!(
                    "cannot encode a {}",
                    CStr::from_ptr(ffi::lua_typename(state, kind)).to_string_lossy()
                ))),
            }
        }
    }
}

impl Slot<'_> {
    unsafe fn table<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let state = self.state;
        let limit = self.options.max_depth;
        if self.depth >= limit {
            return Err(S::Error::custom(format_args!(
                "value nests deeper than {limit} levels (or contains itself)"
            )));
        }
        unsafe {
            // Bounded nesting keeps the walk far inside Luau's stack, so growing it cannot fail.
            let grown = ffi::lua_checkstack(state, 3);
            debug_assert!(grown != 0, "{limit} levels of 3 slots fit in Luau's stack");
            match self.array_length().map_err(S::Error::custom)? {
                Some(length) => {
                    let mut seq = serializer.serialize_seq(Some(length))?;
                    for i in 1..=length as c_int {
                        ffi::lua_rawgeti_(state, self.index, i);
                        let element = seq.serialize_element(&self.top());
                        ffi::lua_pop(state, 1);
                        element?;
                    }
                    seq.end()
                }
                None => {
                    let mut map = serializer.serialize_map(None)?;
                    ffi::lua_pushnil(state);
                    while ffi::lua_next(state, self.index) != 0 {
                        let value = self.top();
                        let key = value.index - 1;
                        let entry = match ffi::lua_type(state, key) {
                            ffi::LUA_TSTRING => map.serialize_entry(text(state, key)?, &value),
                            // Never lua_tolstring a number key, which would break lua_next.
                            ffi::LUA_TNUMBER => match self.options.number_keys {
                                NumberKeys::Text => {
                                    map.serialize_entry(&number_key(ffi::lua_tonumber(state, key)), &value)
                                }
                                NumberKeys::Refuse => {
                                    Err(S::Error::custom("cannot encode a table key that is not a string"))
                                }
                            },
                            _ => Err(S::Error::custom(
                                "cannot encode a table key that is not a string or number",
                            )),
                        };
                        ffi::lua_pop(state, 1);
                        entry?;
                    }
                    map.end()
                }
            }
        }
    }
}

fn number<S: Serializer>(serializer: S, n: f64, non_finite: NonFinite) -> Result<S::Ok, S::Error> {
    if n.fract() == 0.0 && n.abs() <= EXACT {
        serializer.serialize_i64(n as i64)
    } else if n.is_finite() || non_finite == NonFinite::Allow {
        serializer.serialize_f64(n)
    } else {
        Err(S::Error::custom("cannot encode NaN or infinity"))
    }
}

unsafe fn text<'a, E: ser::Error>(state: *mut lua_State, index: c_int) -> Result<&'a str, E> {
    let mut len = 0;
    // SAFETY: the string is on the stack until its slot is popped, after its use.
    let bytes =
        unsafe { std::slice::from_raw_parts(ffi::lua_tolstring(state, index, &mut len).cast::<u8>(), len) };
    std::str::from_utf8(bytes).map_err(|_| E::custom("cannot encode a string that is not UTF-8"))
}

#[inline]
fn number_key(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() <= EXACT {
        itoa::Buffer::new().format(n as i64).to_owned()
    } else {
        n.to_string()
    }
}
