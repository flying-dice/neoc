//! `@lute/net`, as Lute's `lute/net/src` builds it: `@lute/net/client` (`request` and `websocket`, curl in Lute),
//! `@lute/net/server` (`serve`, uWebSockets in Lute) and `@lute/net`, a read-only table of the two.
//!
//! Each behaves as Lute's C++ does where that differs from its `.luau` definitions; see [`client`] and [`server`] for
//! the details. What the script is told of an event (a request to a server, a WebSocket that opens, a message, a
//! close) runs its callback on a thread of its own through the [scheduler](neoc_vm_core::scheduler), as Lute's
//! `scheduleLuauCallback` does, and a live server or client WebSocket keeps the run alive, as its libuv handle keeps
//! Lute's loop alive. The network work runs on tokio, outside the VM: a server answers its sockets while the script
//! runs, and waits for the script only for what the script decides (a handler's response).
//!
//! Errors are raised as Lute raises them, as plain strings ([`neoc_vm_core::lute::function`]).

#![allow(clippy::needless_pass_by_value)] // mlua hands a function its arguments by value

pub mod client;
pub mod server;

use neoc_vm_core::lute::{LuteError, LuteResult};
use neoc_vm_core::mlua::{self, Lua, Table, Value};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::frame::Frame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::{Data, OpCode};

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "net", open }
}

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "net/client", open: client::open }
}

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "net/server", open: server::open }
}

/// `@lute/net`: `{ client = <@lute/net/client>, server = <@lute/net/server> }`, read-only as Lute's `Net::pushLibrary`
/// leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the tables or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let net = lua.create_table()?;
    net.raw_set("client", client::open(lua)?)?;
    net.raw_set("server", server::open(lua)?)?;
    net.set_readonly(true);
    Ok(net)
}

/// `luaL_error`: the message after the calling line.
pub(crate) fn fail<T>(message: impl Into<String>) -> LuteResult<T> {
    Err(LuteError::Located(message.into()))
}

/// `luaL_typename`: an argument's type as Luau names it, `no value` when there is none.
pub(crate) fn type_name(value: &Value) -> &'static str {
    match value {
        Value::UserData(_) | Value::LightUserData(_) => "userdata",
        // Luau has one number type; `integer` is mlua's own name for a number with no fraction
        Value::Integer(_) | Value::Number(_) => "number",
        value => value.type_name(),
    }
}

/// `luaL_typeerrorL(L, index, expected)`, in the function Lute names `function`.
pub(crate) fn type_error<T>(
    index: usize,
    function: &str,
    expected: &str,
    got: Option<&Value>,
) -> LuteResult<T> {
    match got {
        None => fail(format!("missing argument #{index} to '{function}' ({expected} expected)")),
        Some(value) => fail(format!(
            "invalid argument #{index} to '{function}' ({expected} expected, got {})",
            type_name(value)
        )),
    }
}

/// `lua_isstring` and `lua_tolstring`: a string's bytes, or a number's as Luau writes it; nothing for anything else.
pub(crate) fn string_of(lua: &Lua, value: &Value) -> LuteResult<Option<Vec<u8>>> {
    Ok(match value {
        Value::String(text) => Some(text.as_bytes().to_vec()),
        Value::Integer(_) | Value::Number(_) => {
            lua.coerce_string(value.clone())?.map(|text| text.as_bytes().to_vec())
        }
        _ => None,
    })
}

/// `luaL_checkstring(L, index)` (1-based) in the function Lute names `function`.
pub(crate) fn check_string(
    lua: &Lua,
    value: Option<&Value>,
    index: usize,
    function: &str,
) -> LuteResult<Vec<u8>> {
    if let Some(bytes) = value.map(|value| string_of(lua, value)).transpose()?.flatten() {
        return Ok(bytes);
    }
    type_error(index, function, "string", value)
}

/// What a WebSocket sends, as Lute's `extractWebSocketPayload` reads it: a string (or a number, as `lua_isstring`
/// takes one) is a text message, a buffer a binary one.
pub(crate) enum Payload {
    Text(Vec<u8>),
    Binary(Vec<u8>),
}

impl Payload {
    /// The payload argument at `index`, or `luaL_typeerrorL`'s refusal in the function Lute names `function`.
    pub(crate) fn of(lua: &Lua, value: Option<&Value>, index: usize, function: &str) -> LuteResult<Self> {
        if let Some(Value::Buffer(buffer)) = value {
            return Ok(Self::Binary(buffer.to_vec()));
        }
        if let Some(bytes) = value.map(|value| string_of(lua, value)).transpose()?.flatten() {
            return Ok(Self::Text(bytes));
        }
        type_error(index, function, "string or buffer", value)
    }

    /// How many bytes it holds.
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Text(bytes) | Self::Binary(bytes) => bytes.len(),
        }
    }

    /// The message on the wire. Text that is not UTF-8 goes as it is, in a text frame, as curl and uWebSockets send a
    /// script's bytes.
    pub(crate) fn into_message(self) -> Message {
        match self {
            Self::Binary(bytes) => Message::Binary(bytes.into()),
            Self::Text(bytes) => match String::from_utf8(bytes) {
                Ok(text) => Message::Text(text.into()),
                Err(error) => {
                    // coverage-unit-only: the bytes go in a text frame as they are, for a peer that takes them; the only peer a feature has is neoc's, which refuses a text frame that is not UTF-8. Unit test: `tests::a_payload_is_read_and_framed_as_lute_sends_it`
                    Message::Frame(Frame::message(error.into_bytes(), OpCode::Data(Data::Text), true))
                }
            },
        }
    }
}

/// A message received, as Lute hands it to a callback: text as a string, binary as a buffer.
pub(crate) enum Received {
    Text(Vec<u8>),
    Binary(Vec<u8>),
}

impl Received {
    /// The message as a Lua value.
    pub(crate) fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
        match self {
            Self::Text(bytes) => Ok(Value::String(lua.create_string(bytes)?)),
            Self::Binary(bytes) => Ok(Value::Buffer(lua.create_buffer(bytes)?)),
        }
    }
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
