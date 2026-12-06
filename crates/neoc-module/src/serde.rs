//! A Lua ⇄ serde bridge on the raw Lua stack (cargo feature `serde`), for a module that wraps a serde format crate
//! (toml, `serde_yaml`, quick-xml, simd-json's serializer, ...).
//!
//! mlua's own bridge (`to_value`, `from_value`) makes every value an mlua reference and builds an intermediate tree;
//! that per-value conversion, not the format, is what made a `serde_json` port 2–4× slower than `OpenResty`'s cjson.
//! Here, [`encode`] walks a table where it lies on the Lua stack straight into the format's `Serializer`, and
//! [`decode`] pushes what the format's `Deserializer` reports straight onto the stack. Both run inside an mlua-ir
//! function given `lua: &Lua` (through `Lua::exec_raw`), and both return `mlua::Result<Result<T, String>>`: the
//! outer error is Lua itself failing (out of memory) and raises; the inner one is content the format cannot hold,
//! which a module returns as `nil, err`.
//!
//! ```ignore
//! use neoc_module::serde::{self as bridge, Options};
//!
//! /// Write a value as TOML.
//! pub fn encode(lua: &Lua, value: Live<Data>) -> mlua::Result<Result<String, EncodeError>> {
//!     Ok(bridge::encode(lua, value.value, &TOML, |slot| toml::to_string(slot).map_err(|e| e.to_string()))?
//!         .map_err(|reason| EncodeError::Unsupported { reason }))
//! }
//!
//! /// Parse TOML text.
//! pub fn decode(lua: &Lua, text: String) -> mlua::Result<Result<Live<Toml>, DecodeError>> {
//!     Ok(bridge::decode(lua, &TOML, |push| push.value(toml::Deserializer::parse(&text).map_err(|e| e.to_string())?))?
//!         .map(Live::new)
//!         .map_err(|reason| DecodeError::Syntax { reason }))
//! }
//!
//! const TOML: Options = Options { non_finite: NonFinite::Allow, null: Null::Refuse, ..Options::JSON };
//! ```
//!
//! The rules every format shares: a table whose keys are exactly 1..n is an array, an empty table that carries the
//! array marker neoc publishes under [`ARRAY_METATABLE`](crate::ARRAY_METATABLE) is an empty array, any other table
//! is a map; decoded arrays carry the marker, so an empty one round-trips. Strings must be UTF-8 to encode as text.
//! Nesting past [`Options::max_depth`] (a table that contains itself, too) is refused, not overflowed. The rules
//! that differ are [`Options`].

mod decode;
mod encode;

pub use decode::{Push, decode};
pub use encode::{Slot, encode};

use crate::MAX_DEPTH;

/// The rules that differ between formats. Start from [`Options::JSON`] and change what differs:
/// `Options { null: Null::Refuse, ..Options::JSON }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// How an empty table without the array marker is written.
    pub empty_table: EmptyTable,
    /// How a number key of a map is written.
    pub number_keys: NumberKeys,
    /// Whether NaN and the infinities are handed to the format or refused.
    pub non_finite: NonFinite,
    /// What stands for the format's null.
    pub null: Null,
    /// How many containers may nest, in both directions; past it a value is refused. [`MAX_DEPTH`] by default.
    pub max_depth: usize,
}

impl Options {
    /// JSON's rules: an empty table is `{}`, number keys are written as text, NaN and the infinities are refused,
    /// null is the null light userdata, nesting is limited to [`MAX_DEPTH`].
    pub const JSON: Options = Options {
        empty_table: EmptyTable::Object,
        number_keys: NumberKeys::Text,
        non_finite: NonFinite::Refuse,
        null: Null::Sentinel,
        max_depth: MAX_DEPTH,
    };
}

impl Default for Options {
    fn default() -> Self {
        Options::JSON
    }
}

/// How an empty table that does not carry the array marker is written (one that does is always an empty array).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyTable {
    /// As an empty map.
    Object,
    /// As an empty sequence.
    Array,
}

/// How a number key of a map (`{ [1.5] = "x" }`, or a table that is not a sequence) is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberKeys {
    /// As text: `1` for an integral key, Rust's shortest form otherwise (`1.5`).
    Text,
    /// Refused: the format's keys are strings only, and a number key is a mistake.
    Refuse,
}

/// What happens to NaN and the infinities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NonFinite {
    /// Refused, before the format sees them.
    Refuse,
    /// Handed to the format as an `f64` (TOML writes `nan` and `inf`); the format may still refuse them.
    Allow,
}

/// What stands for the format's null.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Null {
    /// The null light userdata (`mlua::Value::NULL`, what a module exports as `mlua_ir::Null`): a decoded null is it,
    /// and it and `nil` are encoded as the format's null (serde's unit).
    Sentinel,
    /// The format has no null: encoding `nil` or the null light userdata is refused, and so is a null the
    /// deserializer reports.
    Refuse,
}

#[cfg(test)]
#[path = "serde/tests.rs"]
mod tests;
