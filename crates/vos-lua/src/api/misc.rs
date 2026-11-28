//! `app.id`, `app.open_window`, `app.notify`.

use super::{json::Json, shared};
use crate::vm::{Effect, Shared};
use mlua_ir::{IntoLuaRet, Registry, Shape, Unknown};
use neoc_vm::mlua::{self, IntoLua as _, Lua, Value as LuaValue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// `app.id`: the id of the app whose VM the module is built in. A module's constant is a value of the Rust
/// program; this one is read from the VM when the module's table is made, and declared a string.
#[derive(Clone, Copy, Debug)]
pub struct ThisApp;

impl Shape for ThisApp {
    fn shape(reg: &mut Registry) -> mlua_ir::ir::Ty {
        String::shape(reg)
    }
}

impl IntoLuaRet for ThisApp {
    fn into_lua_ret(self, lua: &Lua, _: &'static str) -> mlua::Result<LuaValue> {
        shared(lua)?.app.as_str().into_lua(lua)
    }
}

mlua_ir::unknown_reason!(
    /// Why the params of a window have no declared shape.
    PageData = "JSON the app hands its own page: its shape is the app's"
);

/// What `app.open_window` hands the page: named JSON values.
pub type WindowParams = Json<BTreeMap<String, Unknown<PageData>>>;

pub(super) fn open_window(sh: &Shared, params: Option<WindowParams>) -> mlua::Result<()> {
    sh.writable("app.open_window")?;
    let params = match params.map(|params| params.value) {
        None => Value::Null,
        Some(named @ Value::Object(_)) => named,
        // an empty table reads as `[]`: no parameters
        Some(Value::Array(none)) if none.is_empty() => Value::Null,
        // an app has one window, so there is no name to give: `app.open_window("settings")` is a mistake
        Some(_) => return Err(mlua::Error::runtime(
            "app.open_window: `params` is a table of named values (an app has one window: it takes no name)",
        )),
    };
    sh.push_effect(Effect::OpenWindow { name: Shared::WINDOW.to_owned(), params })
}

/// A notification: a title, an optional body and an optional member it is for, and no other key. The host adds
/// which app sent it.
#[derive(Clone, Debug, Serialize, Deserialize, Shape)]
#[serde(deny_unknown_fields)]
#[shape(module = "vos:app")]
pub struct Notification {
    /// 1 to 200 characters, not blank.
    pub title: String,
    /// Up to 2000 characters.
    pub body: Option<String>,
    /// A member's id (`app.members.list()`): only the clients on that person's paired devices get it. Without
    /// it, every client does. An agent, a deactivated person, or an id that is no member reaches no client,
    /// and that does not raise.
    pub to: Option<String>,
}

/// The longest title a notification takes, in characters.
const MAX_TITLE: usize = 200;
/// The longest body a notification takes, in characters.
const MAX_BODY: usize = 2000;

pub(super) fn notify(sh: &Shared, notification: Notification) -> mlua::Result<()> {
    sh.writable("app.notify")?;
    let Notification { title, body, to } = notification;
    if title.chars().count() > MAX_TITLE || title.trim().is_empty() {
        return Err(mlua::Error::runtime(format!(
            "app.notify: `title` must be 1 to {MAX_TITLE} characters, not blank"
        )));
    }
    if body.as_ref().is_some_and(|body| body.chars().count() > MAX_BODY) {
        return Err(mlua::Error::runtime(format!(
            "app.notify: `body` must be at most {MAX_BODY} characters"
        )));
    }
    if to.as_ref().is_some_and(String::is_empty) {
        return Err(mlua::Error::runtime("app.notify: `to` is a member's id, not empty"));
    }
    let to = to.map(vos_domain::MemberId);
    sh.push_notification(vos_domain::Notification { app: sh.app.clone(), title, body, to })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mlua_ir::FromLuaArg as _;

    /// `app.id` is declared a string, not a type of its own.
    #[test]
    fn the_id_is_declared_a_string() {
        assert_eq!(ThisApp::shape(&mut Registry::new()), mlua_ir::ir::Ty::String);
        // and what a notification refuses is refused by its shape: a key it does not have
        let lua = Lua::new();
        let table: LuaValue = lua.load("return { title = 'x', at = 'later' }").eval().unwrap();
        let refused = Notification::from_lua_arg(table, &lua).unwrap_err();
        assert!(refused.contains("at"), "{refused}");
    }
}
