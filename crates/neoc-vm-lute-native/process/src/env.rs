//! `process.env`, as Lute's `envIndex`, `envNewindex` and `envIter` build it: an empty table whose metatable reads,
//! writes and walks the program's environment.
//!
//! Lute writes with libuv's `uv_os_setenv` and `uv_os_unsetenv` (`setenv`, `unsetenv`). Rust offers those only as
//! `unsafe` (another thread may be reading the environment), which the workspace forbids, so a write here goes to
//! this program's own record of changes: reads, walks, `homedir`, `system`'s shell, the processes `run` and
//! `system` start and `@lute/net`'s proxy variables ([`crate::env_var`]) all see it, as they would see `setenv`'s. What does not: code outside `@lute/process` that reads
//! the environment itself (`@neoc/env`, the processes `@neoc/process` starts).
//!
//! On Windows a variable's name is matched without regard to case, ordinally, as the system and libuv match it
//! (`Path` and `PATH` are one variable, `STRAßE` and `STRASSE` two), in reads, writes, walks and what the processes
//! started are given; elsewhere it is matched exactly.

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

/// Whether `a` and `b` name the same variable: on Windows without regard to case, ordinally, as the system compares
/// names (`CompareStringOrdinal` with `bIgnoreCase`, which the standard library's `Command` uses too): each UTF-16
/// code unit by its own upper case, so `STRAßE` and `STRASSE` stay two variables. Exactly elsewhere.
fn same_name(a: &[u8], b: &[u8]) -> bool {
    #[cfg(windows)]
    {
        a == b || ordinal_upper(a) == ordinal_upper(b)
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

/// The name as Windows' ordinal comparison without case sees it: its UTF-16 code units, each made upper case where
/// it has one upper case of one code unit (`a` is `A`, `ǅ` is `Ǆ`), and kept where it has none or more (`ß`, whose
/// upper case is `SS`) and where it is half of a surrogate pair.
#[cfg(any(windows, test))]
fn ordinal_upper(name: &[u8]) -> Vec<u16> {
    let upper = |unit: u16| {
        char::from_u32(u32::from(unit))
            .and_then(|c| {
                let mut upper = c.to_uppercase();
                match (upper.next(), upper.next()) {
                    (Some(one), None) => u16::try_from(u32::from(one)).ok(),
                    _ => None,
                }
            })
            .unwrap_or(unit)
    };
    String::from_utf8_lossy(name).encode_utf16().map(upper).collect()
}

/// The value of the variable `name` (bytes as C reads them), as `getenv` would give it after the script's changes.
pub fn get(name: &[u8]) -> Option<Vec<u8>> {
    if let Some((_, value)) = changes().iter().find(|(key, _)| same_name(key, name)) {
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
        .filter_map(|(key, value)| match made.iter().find(|(name, _)| same_name(name, &key)) {
            Some((_, now)) => now.clone().map(|now| (key, now)),
            None => Some((key, value)),
        })
        .collect();
    for (name, value) in made.iter() {
        if let Some(value) = value
            && !vars.iter().any(|(key, _)| same_name(key, name))
        {
            vars.push((name.clone(), value.clone()));
        }
    }
    vars
}

/// The script's changes, for a process about to start: what to set and what to remove. (On Windows the standard
/// library's `Command` matches the names it is given without regard to case, as [`same_name`] does.)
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
    // a change to a variable already changed keeps the name it was first written with, as the system keeps a
    // variable's name when it is set again under another case
    match changes.iter_mut().find(|(key, _)| same_name(key, &name)) {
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

    #[test]
    fn a_name_is_matched_as_the_system_matches_it() {
        let (upper, mixed) =
            (b"NEOC_LUTE_PROCESS_CASE_TEST".to_vec(), b"Neoc_Lute_Process_Case_Test".to_vec());
        set(mixed.clone(), Some(b"v".to_vec())).unwrap();
        let walked = all().iter().filter(|(key, _)| key.eq_ignore_ascii_case(&upper)).count();
        if cfg!(windows) {
            // one variable, whichever case names it
            assert_eq!(get(&upper).as_deref(), Some(&b"v"[..]));
            set(upper.clone(), Some(b"w".to_vec())).unwrap();
            assert_eq!(get(&mixed).as_deref(), Some(&b"w"[..]));
            assert_eq!(walked, 1);
            set(upper.clone(), None).unwrap();
            assert_eq!(get(&mixed), None);
        } else {
            assert_eq!(get(&upper), None);
            assert_eq!(walked, 1);
            set(mixed.clone(), None).unwrap();
        }
        assert!(super::same_name(b"X", b"X"));
        assert_eq!(super::same_name(b"Path", b"PATH"), cfg!(windows));
        assert_eq!(super::same_name("straße".as_bytes(), "STRAßE".as_bytes()), cfg!(windows));
        assert!(!super::same_name("STRAßE".as_bytes(), b"STRASSE"));
    }

    /// Windows' ordinal comparison makes each code unit upper case alone: never one into two, never across a
    /// surrogate pair.
    #[test]
    fn the_ordinal_upper_case_is_one_code_unit_for_one() {
        let upper = |name: &str| String::from_utf16(&super::ordinal_upper(name.as_bytes())).unwrap();
        assert_eq!(upper("Path_x9"), "PATH_X9");
        assert_eq!(upper("straße"), "STRAßE");
        assert_eq!(upper("ǅé"), "ǄÉ");
        // `𐐨` (U+10428) has an upper case, `𐐀`, but only as a pair, which Windows does not look at
        assert_eq!(upper("𐐨"), "𐐨");
        assert_ne!(super::ordinal_upper("STRAßE".as_bytes()), super::ordinal_upper(b"STRASSE"));
    }
}
