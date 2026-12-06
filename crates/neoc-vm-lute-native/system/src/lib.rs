//! `@lute/system`, as Lute's `lute/system/src/system.cpp` builds it (`luteopen_system`): a read-only table.
//!
//! Only what neoc implements is in the table, each as Lute's C++ gives it; the rest of Lute's (`cpus`, `threadCount`,
//! `freeMemory`, `totalMemory`, `hostName`, `uptime`, `tmpdir`) is absent until it is built, not imitated.

use mlua::{Lua, Table};

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "system", open }
}

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let system = lua.create_table()?;
    let (os, arch) = uname();
    system.raw_set("os", os)?;
    system.raw_set("arch", arch)?;
    system.set_readonly(true);
    Ok(system)
}

/// The system's name and machine, as libuv's `uv_os_uname` gives them to Lute: `uname`'s `sysname` and `machine` on
/// Unix (`Darwin` and `arm64`, `Linux` and `x86_64`).
#[cfg(unix)]
fn uname() -> (String, String) {
    let name = rustix::system::uname();
    (name.sysname().to_string_lossy().into_owned(), name.machine().to_string_lossy().into_owned())
}

/// On Windows, libuv names the system `Windows_NT` and the machine by the processor's architecture (`x86_64`,
/// `arm64`, `i686`, `arm`). neoc reads the architecture it was built for, which is the processor's unless the program
/// runs emulated.
#[cfg(not(unix))]
fn uname() -> (String, String) {
    let machine = match std::env::consts::ARCH {
        "x86_64" => "x86_64",
        "aarch64" => "arm64",
        "x86" => "i686",
        "arm" => "arm",
        _ => "unknown",
    };
    ("Windows_NT".to_owned(), machine.to_owned())
}

#[cfg(test)]
mod tests {
    use super::open;

    #[test]
    fn os_and_arch_are_unames_and_the_table_is_read_only() {
        let lua = mlua::Lua::new();
        let system = open(&lua).unwrap();
        assert!(system.is_readonly());
        let os: String = system.get("os").unwrap();
        let expected = match std::env::consts::OS {
            "macos" => "Darwin",
            "linux" => "Linux",
            "windows" => "Windows_NT",
            other => other,
        };
        assert_eq!(os, expected);
        assert!(!system.get::<String>("arch").unwrap().is_empty());
    }

    #[test]
    fn the_module_is_registered_at_lute_system() {
        assert!(neoc_vm_core::lute::module("system").is_some());
    }
}
