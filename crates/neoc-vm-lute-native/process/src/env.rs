//! `process.env`, as Lute's `envIndex`, `envNewindex` and `envIter` build it: an empty table whose metatable reads,
//! writes and walks the program's environment.
//!
//! Lute writes with libuv's `uv_os_setenv` and `uv_os_unsetenv` (`setenv`, `unsetenv`). Rust offers those only as
//! `unsafe` (another thread may be reading the environment), which the workspace forbids, so a write here goes to
//! this program's own record of changes: reads, walks, `homedir`, `system`'s shell and the processes `run` and
//! `system` start all see it, as they would see `setenv`'s. What does not: code outside `@lute/process` that reads
//! the environment itself (`std:env`, the processes `std:process` starts).

use std::ffi::OsString;
use std::sync::{Mutex, MutexGuard, PoisonError};

use neoc_vm_core::lute::{LuteError, LuteResult, function};
use neoc_vm_core::mlua::{self, Lua, MultiValue, Table, Value};

use crate::uv::{c_str, check_arg, os_bytes, os_string};

/// One change to a variable: its name, and its value (`None`: unset).
type Change = (Vec<u8>, Option<Vec<u8>>);

/// The changes a script made to the environment, by name in the order first made.
static CHANGES: Mutex<Vec<Change>> = Mutex::new(Vec::new());

fn changes() -> MutexGuard<'static, Vec<Change>> {
    CHANGES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The value of the variable `name` (bytes as C reads them), as `getenv` would give it after the script's changes.
pub fn get(name: &[u8]) -> Option<Vec<u8>> {
    if let Some((_, value)) = changes().iter().find(|(key, _)| key == name) {
        return value.clone();
    }
    // `getenv` finds nothing under a name that no variable can have
    if name.is_empty() || name.contains(&b'=') {
        return None;
    }
    std::env::var_os(os_string(name.to_vec())).map(|value| os_bytes(&value))
}

/// Every variable, as `uv_os_environ` lists them after the script's changes: the program's in their order, a changed
/// one in its place, a new one after them.
pub fn all() -> Vec<(Vec<u8>, Vec<u8>)> {
    let made = changes();
    let mut vars: Vec<(Vec<u8>, Vec<u8>)> = std::env::vars_os()
        .map(|(key, value)| (os_bytes(&key), os_bytes(&value)))
        .filter_map(|(key, value)| match made.iter().find(|(name, _)| *name == key) {
            Some((_, now)) => now.clone().map(|now| (key, now)),
            None => Some((key, value)),
        })
        .collect();
    for (name, value) in made.iter() {
        if let Some(value) = value
            && !vars.iter().any(|(key, _)| key == name)
        {
            vars.push((name.clone(), value.clone()));
        }
    }
    vars
}

/// The script's changes, for a process about to start: what to set and what to remove.
pub fn apply(command: &mut std::process::Command) {
    for (name, value) in changes().iter() {
        let name: OsString = os_string(name.clone());
        match value {
            Some(value) => command.env(name, os_string(value.clone())),
            None => command.env_remove(name),
        };
    }
}

/// Records `setenv(name, value)` (`value` `None`: `unsetenv(name)`), refused as both refuse a name that is empty or
/// holds `=` (`EINVAL`).
fn set(name: Vec<u8>, value: Option<Vec<u8>>) -> Result<(), ()> {
    if name.is_empty() || name.contains(&b'=') {
        return Err(());
    }
    let mut changes = changes();
    match changes.iter_mut().find(|(key, _)| *key == name) {
        Some(entry) => entry.1 = value,
        None => changes.push((name, value)),
    }
    Ok(())
}

/// The `env` table: empty, with the metatable that reaches the environment.
///
/// # Errors
/// Fails when the engine cannot allocate the tables or functions.
pub fn table(lua: &Lua) -> mlua::Result<Table> {
    let meta = lua.create_table()?;
    meta.raw_set("__index", function(lua, index)?)?;
    meta.raw_set("__newindex", function(lua, new_index)?)?;
    meta.raw_set("__iter", function(lua, iter)?)?;
    let env = lua.create_table()?;
    env.set_metatable(Some(meta))?;
    Ok(env)
}

/// `env[name]`: the variable's value, or `nil` when it is not set.
fn index(lua: &Lua, args: MultiValue) -> LuteResult<Value> {
    let args: Vec<Value> = args.into_iter().collect();
    let name = c_str(check_arg(lua, &args, 2, "__index")?);
    Ok(match get(&name) {
        Some(value) => Value::String(lua.create_string(value)?),
        None => Value::Nil,
    })
}

/// `env[name] = value`: sets the variable, or unsets it when `value` is `nil`.
fn new_index(lua: &Lua, args: MultiValue) -> LuteResult<()> {
    let args: Vec<Value> = args.into_iter().collect();
    let name = c_str(check_arg(lua, &args, 2, "__newindex")?);
    let value = match args.get(2) {
        None | Some(Value::Nil) => None,
        Some(_) => Some(c_str(check_arg(lua, &args, 3, "__newindex")?)),
    };
    set(name, value)
        .map_err(|()| LuteError::Located("Failed to set environment variable: invalid argument".to_owned()))
}

/// `for name, value in env`: the variables as they are when the loop starts.
fn iter(lua: &Lua, _: MultiValue) -> LuteResult<mlua::Function> {
    let vars = all();
    let next = Mutex::new(0_usize);
    Ok(lua.create_function(move |lua, _: MultiValue| {
        let mut at = next.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((name, value)) = vars.get(*at) else {
            return Ok(MultiValue::new());
        };
        *at += 1;
        Ok(MultiValue::from_iter([
            Value::String(lua.create_string(c_str(name.clone()))?),
            Value::String(lua.create_string(c_str(value.clone()))?),
        ]))
    })?)
}

#[cfg(test)]
mod tests {
    use super::{all, get, set};

    #[test]
    fn a_change_is_read_walked_and_undone() {
        let name = b"NEOC_LUTE_PROCESS_ENV_TEST".to_vec();
        assert_eq!(get(&name), None);
        set(name.clone(), Some(b"one".to_vec())).unwrap();
        assert_eq!(get(&name).as_deref(), Some(&b"one"[..]));
        assert!(all().iter().any(|(key, value)| *key == name && value == b"one"));
        set(name.clone(), None).unwrap();
        assert_eq!(get(&name), None);
        assert!(!all().iter().any(|(key, _)| *key == name));
    }

    /// A variable the program started with is replaced in its place and can be removed from the walk; both are put
    /// back at the end so the tests that start processes see what they did.
    #[test]
    fn a_change_to_an_inherited_variable_replaces_it_in_the_walk() {
        // cargo sets this for a test it runs; without it there is nothing inherited to change
        let name = b"CARGO_PKG_NAME".to_vec();
        let Some(original) = get(&name) else { return };
        set(name.clone(), Some(b"changed".to_vec())).unwrap();
        let walked = all();
        let hits: Vec<_> = walked.iter().filter(|(key, _)| *key == name).collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].1, b"changed");
        set(name.clone(), None).unwrap();
        assert!(!all().iter().any(|(key, _)| *key == name));
        set(name.clone(), Some(original.clone())).unwrap();
        assert_eq!(get(&name), Some(original));
    }

    #[test]
    fn a_name_setenv_refuses_is_refused() {
        assert!(set(Vec::new(), Some(b"x".to_vec())).is_err());
        assert!(set(b"A=B".to_vec(), None).is_err());
        assert_eq!(get(b"A=B"), None);
    }
}
