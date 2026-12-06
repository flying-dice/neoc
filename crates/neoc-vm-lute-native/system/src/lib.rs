//! `@lute/system`, as Lute's `lute/system/src/system.cpp` builds it (`luteopen_system`): a read-only table.
//!
//! Each value is what Lute's C++ gives, read from the source libuv 1.50 reads, where Lute's code differs from its
//! `.luau` definitions: `os` is uname's system name (`Darwin`), memory is in MiB, not bytes. Only what neoc implements
//! is in the table; `cpus` is absent until it is built, not imitated: Lute's per-processor times come from a Mach call
//! on macOS that no safe Rust API offers.

use mlua::{Function, Lua, Table};

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "system", open }
}

/// Bytes in a MiB: Lute divides libuv's byte counts by it (`BYTES_PER_MB`).
const BYTES_PER_MB: f64 = 1024.0 * 1024.0;

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let system = lua.create_table()?;
    system.raw_set("threadCount", lua.create_function(|_, ()| Ok(thread_count()))?)?;
    system.raw_set("freeMemory", lua.create_function(|_, ()| Ok(mib(free_memory())))?)?;
    system.raw_set("totalMemory", lua.create_function(|_, ()| Ok(mib(total_memory())))?)?;
    system.raw_set("hostName", host_name(lua)?)?;
    system.raw_set("uptime", lua.create_function(|_, ()| Ok(uptime()))?)?;
    system.raw_set("tmpdir", lua.create_function(|_, ()| Ok(tmpdir()))?)?;
    let (os, arch) = uname();
    system.raw_set("os", os)?;
    system.raw_set("arch", arch)?;
    system.set_readonly(true);
    Ok(system)
}

/// `threadCount()`: the threads the program may run on at once, as libuv's `uv_available_parallelism` counts them
/// (the processors it may be scheduled on, within a cgroup's quota on Linux), and at least 1.
fn thread_count() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
}

/// `bytes` in MiB, as Lute gives them: `static_cast<double>(bytes) / BYTES_PER_MB`.
#[allow(clippy::cast_precision_loss)]
fn mib(bytes: u64) -> f64 {
    bytes as f64 / BYTES_PER_MB
}

/// A reading of the machine's memory, RAM only.
fn memory() -> sysinfo::System {
    sysinfo::System::new_with_specifics(
        sysinfo::RefreshKind::nothing().with_memory(sysinfo::MemoryRefreshKind::nothing().with_ram()),
    )
}

/// The machine's memory in bytes, as libuv's `uv_get_total_memory` reads it: `MemTotal` on Linux, `hw.memsize` on
/// macOS, the physical total on Windows.
fn total_memory() -> u64 {
    memory().total_memory()
}

/// The memory free for use in bytes, as libuv's `uv_get_free_memory` reads it: `MemAvailable` on Linux, the available
/// physical memory on Windows. On macOS libuv counts the free pages with the speculative ones; the reading neoc has
/// counts the free pages alone, which can be a little less.
fn free_memory() -> u64 {
    let memory = memory();
    if cfg!(target_os = "macos") { memory.free_memory() } else { memory.available_memory() }
}

/// `hostName()`: the machine's host name, as libuv's `uv_os_gethostname` gives it (`gethostname`).
fn host_name(lua: &Lua) -> mlua::Result<Function> {
    lua.create_function(|_, ()| {
        host_name_now().ok_or_else(|| mlua::Error::runtime("failed to get hostname: the system gave none"))
    })
}

/// The host name: `uname`'s node name on Unix, which is what `gethostname` gives. It cannot fail there; it can on
/// Windows.
#[cfg(unix)]
#[allow(clippy::unnecessary_wraps)]
fn host_name_now() -> Option<String> {
    Some(rustix::system::uname().nodename().to_string_lossy().into_owned())
}

/// The host name on Windows, the computer's DNS host name.
#[cfg(not(unix))]
fn host_name_now() -> Option<String> {
    sysinfo::System::host_name()
}

/// `uptime()`: seconds since the machine started, as libuv's `uv_uptime` gives them: `/proc/uptime` on Linux, with
/// its fraction; whole seconds elsewhere.
fn uptime() -> f64 {
    #[cfg(target_os = "linux")]
    if let Some(seconds) = std::fs::read_to_string("/proc/uptime").ok().as_deref().and_then(parse_proc_uptime)
    {
        return seconds;
    }
    // Seconds since boot fit an f64 exactly for far longer than any machine runs.
    #[allow(clippy::cast_precision_loss)]
    let seconds = sysinfo::System::uptime() as f64;
    seconds
}

/// The first number in `/proc/uptime` (`"12345.67 54321.00"`), as libuv's `sscanf("%lf")` reads it.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_proc_uptime(text: &str) -> Option<f64> {
    text.split_whitespace().next()?.parse().ok()
}

/// `tmpdir()`: the folder for temporary files, as libuv's `uv_os_tmpdir` finds it.
fn tmpdir() -> String {
    tmpdir_from(|name| std::env::var_os(name).map(|value| value.to_string_lossy().into_owned()))
}

/// On Unix, libuv takes the first of `TMPDIR`, `TMP`, `TEMP` and `TEMPDIR` that is set (even to nothing), else
/// `/tmp`, and drops one trailing `/` unless that is all there is.
#[cfg(unix)]
fn tmpdir_from(var: impl Fn(&str) -> Option<String>) -> String {
    let mut dir = ["TMPDIR", "TMP", "TEMP", "TEMPDIR"]
        .into_iter()
        .find_map(&var)
        .unwrap_or_else(|| if cfg!(target_os = "android") { "/data/local/tmp" } else { "/tmp" }.to_owned());
    if dir.len() > 1 && dir.ends_with('/') {
        dir.pop();
    }
    dir
}

/// On Windows, libuv asks `GetTempPathW` and drops the trailing `\` unless the folder is a drive's root (`C:\`).
#[cfg(not(unix))]
fn tmpdir_from(_var: impl Fn(&str) -> Option<String>) -> String {
    let mut dir = std::env::temp_dir().to_string_lossy().into_owned();
    if dir.ends_with('\\') && !dir.ends_with(":\\") {
        dir.pop();
    }
    dir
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

    fn system() -> (mlua::Lua, mlua::Table) {
        let lua = mlua::Lua::new();
        let system = open(&lua).unwrap();
        (lua, system)
    }

    fn call<T: mlua::FromLua>(system: &mlua::Table, name: &str) -> T {
        system.get::<mlua::Function>(name).unwrap().call(()).unwrap()
    }

    #[test]
    fn os_and_arch_are_unames_and_the_table_is_read_only() {
        let (_lua, system) = system();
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
    fn cpus_is_absent_until_it_is_built() {
        let (_lua, system) = system();
        assert!(system.get::<mlua::Value>("cpus").unwrap().is_nil());
    }

    #[test]
    fn thread_count_is_the_available_parallelism() {
        let (_lua, system) = system();
        let count: usize = call(&system, "threadCount");
        assert_eq!(count, std::thread::available_parallelism().unwrap().get());
    }

    #[test]
    fn memory_is_in_mib_and_free_is_at_most_total() {
        let (_lua, system) = system();
        let total: f64 = call(&system, "totalMemory");
        let free: f64 = call(&system, "freeMemory");
        let bytes = super::memory().total_memory();
        assert!((total - super::mib(bytes)).abs() < f64::EPSILON, "{total} MiB of {bytes} bytes");
        assert!((super::mib(3 * 1024 * 1024) - 3.0).abs() < f64::EPSILON);
        assert!(free > 0.0 && free <= total, "{free} of {total}");
    }

    #[test]
    fn host_name_uptime_and_tmpdir_are_given() {
        let (_lua, system) = system();
        assert!(!call::<String>(&system, "hostName").is_empty());
        assert!(call::<f64>(&system, "uptime") > 0.0);
        assert!(!call::<String>(&system, "tmpdir").is_empty());
    }

    #[test]
    fn proc_uptime_keeps_its_fraction() {
        assert_eq!(super::parse_proc_uptime("12345.67 54321.00\n"), Some(12345.67));
        assert_eq!(super::parse_proc_uptime(""), None);
    }

    #[cfg(unix)]
    #[test]
    fn tmpdir_takes_the_first_variable_set_and_drops_a_trailing_slash() {
        use super::tmpdir_from;
        let vars = |set: &'static [(&'static str, &'static str)]| {
            move |name: &str| set.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_owned())
        };
        assert_eq!(tmpdir_from(vars(&[])), "/tmp");
        assert_eq!(tmpdir_from(vars(&[("TEMP", "/var/t/"), ("TMP", "/x")])), "/x");
        assert_eq!(tmpdir_from(vars(&[("TEMPDIR", "/var/t/")])), "/var/t");
        assert_eq!(tmpdir_from(vars(&[("TMPDIR", "/")])), "/");
        assert_eq!(tmpdir_from(vars(&[("TMPDIR", ""), ("TMP", "/x")])), "");
    }

    #[test]
    fn the_module_is_registered_at_lute_system() {
        assert!(neoc_vm_core::lute::module("system").is_some());
    }
}
