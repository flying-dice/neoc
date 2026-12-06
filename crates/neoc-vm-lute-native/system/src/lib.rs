//! `@lute/system`, as Lute's `lute/system/src/system.cpp` builds it (`luteopen_system`): a read-only table.
//!
//! Each value is what Lute's C++ gives, read from the source libuv 1.50 reads, where Lute's code differs from its
//! `.luau` definitions: `os` is uname's system name (`Darwin`), memory is in MiB, not bytes. Only what neoc implements
//! is in the table; `cpus` is absent until it is built, not imitated: Lute's per-processor times come from a Mach call
//! on macOS that no safe Rust API offers.

use neoc_vm_core::lute::{LuteError, LuteResult, function};
use neoc_vm_core::mlua::{self, Function, Lua, Table};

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
    system.raw_set("threadCount", function(lua, |_, ()| Ok(thread_count()))?)?;
    system.raw_set("freeMemory", function(lua, |_, ()| Ok(mib(free_memory())))?)?;
    system.raw_set("totalMemory", function(lua, |_, ()| Ok(mib(total_memory())))?)?;
    system.raw_set("hostName", host_name(lua)?)?;
    system.raw_set("uptime", function(lua, |_, ()| uptime())?)?;
    system.raw_set("tmpdir", function(lua, |lua, ()| Ok(lua.create_string(tmpdir())?))?)?;
    let (os, arch) = uname();
    system.raw_set("os", os)?;
    system.raw_set("arch", arch)?;
    system.set_readonly(true);
    Ok(system)
}

/// `threadCount()`: the threads the program may run on at once, as libuv 1.50's `uv_available_parallelism` counts
/// them, and at least 1. On Linux that is the processors of the thread's affinity mask, lowered to what its cgroup's
/// CPU quota, scaled by its CPU weight, allows ([`constrained`]); elsewhere the processors it may be scheduled on.
fn thread_count() -> u32 {
    #[cfg(target_os = "linux")]
    {
        let affinity = rustix::thread::sched_getaffinity(None)
            .map_or_else(|_| processors(), |set| i64::from(set.count()));
        let cgroup = read_limited("/proc/self/cgroup");
        let constraint = cgroup.as_deref().and_then(|cgroup| cpu_constraint(cgroup, read_limited));
        constrained(affinity, constraint)
    }
    #[cfg(not(target_os = "linux"))]
    constrained(processors(), None)
}

/// The processors the program may be scheduled on, as the system counts them.
fn processors() -> i64 {
    std::thread::available_parallelism().map_or(-1, |count| i64::try_from(count.get()).unwrap_or(i64::MAX))
}

/// A file's text as libuv's `uv__slurp` reads it into its 1024-byte buffer: at most 1023 bytes.
#[cfg(target_os = "linux")]
fn read_limited(path: &str) -> Option<String> {
    let mut bytes = std::fs::read(path).ok()?;
    bytes.truncate(1023);
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// A cgroup's CPU constraint, as libuv's `uv__cpu_constraint` holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
struct CpuConstraint {
    /// The CPU time the group may use each period (`i64::MAX` for `max`).
    quota_per_period: i64,
    /// The period's length.
    period_length: i64,
    /// The group's CPU weight as a share of the default: `cpu.weight / 100` (v2), `cpu.shares / 1024` (v1).
    proportions: f64,
}

/// `count` lowered by `constraint` as `uv_available_parallelism` lowers it: when the period is positive, the quota per
/// period times the proportions, truncated, if that is fewer; and at least 1. libuv 1.50 does this even for a cgroup
/// v1 quota of `-1` (no limit), which brings the count to 1; neoc does as Lute does.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn constrained(count: i64, constraint: Option<CpuConstraint>) -> u32 {
    let mut count = count;
    if let Some(constraint) = constraint.filter(|constraint| constraint.period_length > 0) {
        let with_cgroup =
            constraint.quota_per_period as f64 / constraint.period_length as f64 * constraint.proportions;
        if with_cgroup < count as f64 {
            count = with_cgroup as i64;
        }
    }
    u32::try_from(count.max(1)).unwrap_or(u32::MAX)
}

/// The CPU constraint of the cgroup `/proc/self/cgroup` names, as libuv's `uv__get_constrained_cpu` reads it, with
/// `read` giving a file's text: cgroup v2 when the file starts `0::/` (`cpu.max` and `cpu.weight`), else v1 (the
/// `:cpu,` controller's `cpu.cfs_quota_us`, `cpu.cfs_period_us` and `cpu.shares`). `None` where libuv fails.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn cpu_constraint(cgroup: &str, read: impl Fn(&str) -> Option<String>) -> Option<CpuConstraint> {
    if let Some(rest) = cgroup.strip_prefix("0::/") {
        let group = rest.split('\n').next().unwrap_or_default();
        let max = read(&format!("/sys/fs/cgroup/{group}/cpu.max"))?;
        let mut fields = max.split_whitespace();
        let quota = fields.next()?;
        let quota: String = quota.chars().take(15).collect();
        let period_length = scan_integer(fields.next()?)?;
        let quota_per_period = if quota.starts_with("max") { i64::MAX } else { scan_integer(&quota)? };
        let weight = scan_integer(&read(&format!("/sys/fs/cgroup/{group}/cpu.weight"))?)?;
        #[allow(clippy::cast_precision_loss)]
        let proportions = weight as f64 / 100.0;
        return Some(CpuConstraint { quota_per_period, period_length, proportions });
    }
    let start = cgroup.find(":cpu,")? + ":cpu,".len();
    let group = cgroup[start..].split('\n').next().unwrap_or_default();
    let file =
        |name: &str| read(&format!("/sys/fs/cgroup/{group}/{name}")).and_then(|text| scan_integer(&text));
    let quota_per_period = file("cpu.cfs_quota_us")?;
    let period_length = file("cpu.cfs_period_us")?;
    #[allow(clippy::cast_precision_loss)]
    let proportions = file("cpu.shares")? as f64 / 1024.0;
    Some(CpuConstraint { quota_per_period, period_length, proportions })
}

/// The integer at the start of `text`, as `sscanf("%lld")` reads it: leading white space, an optional sign, then
/// digits, stopping at the first other character. `None` when there are no digits.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn scan_integer(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    let value: i64 = digits[..end].parse().ok()?;
    Some(if negative { -value } else { value })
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
/// physical memory on Windows.
#[cfg(not(target_os = "macos"))]
fn free_memory() -> u64 {
    memory().available_memory()
}

/// The memory free for use in bytes on macOS, as libuv's `uv_get_free_memory` reads it: `host_statistics`'
/// `free_count`, which the kernel gives as its free pages plus its speculative ones, times the page size. 0 when the
/// counts cannot be read, as libuv gives.
#[cfg(target_os = "macos")]
fn free_memory() -> u64 {
    let count = |name: &str| {
        use sysctl::Sysctl as _;
        sysctl::Ctl::new(name).and_then(|ctl| ctl.value()).ok().and_then(|value| match value {
            sysctl::CtlValue::Int(n) | sysctl::CtlValue::S32(n) => u64::try_from(n).ok(),
            sysctl::CtlValue::Uint(n) | sysctl::CtlValue::U32(n) => Some(u64::from(n)),
            sysctl::CtlValue::Long(n) | sysctl::CtlValue::S64(n) => u64::try_from(n).ok(),
            sysctl::CtlValue::Ulong(n) | sysctl::CtlValue::U64(n) => Some(n),
            _ => None,
        })
    };
    let (Some(free), Some(speculative)) = (count("vm.page_free_count"), count("vm.page_speculative_count"))
    else {
        return 0;
    };
    let page = u64::try_from(rustix::param::page_size()).unwrap_or(0);
    (free + speculative).saturating_mul(page)
}

/// `hostName()`: the machine's host name, as libuv's `uv_os_gethostname` gives it (`gethostname`), and Lute's
/// `luaL_error` when there is none.
fn host_name(lua: &Lua) -> mlua::Result<Function> {
    function(lua, |_, ()| {
        host_name_now()
            .ok_or_else(|| LuteError::Located("failed to get hostname: the system gave none".to_owned()))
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
/// its fraction; on macOS the whole seconds from `kern.boottime` to now, and an error, as Lute raises libuv's, when the
/// boot time cannot be read. Elsewhere whole seconds: on Windows libuv keeps the milliseconds of `GetTickCount64`, which
/// no safe Rust API reads.
#[cfg(not(target_os = "macos"))]
#[allow(clippy::unnecessary_wraps)]
fn uptime() -> LuteResult<f64> {
    #[cfg(target_os = "linux")]
    if let Some(seconds) = std::fs::read_to_string("/proc/uptime").ok().as_deref().and_then(parse_proc_uptime)
    {
        return Ok(seconds);
    }
    // Seconds since boot fit an f64 exactly for far longer than any machine runs.
    #[allow(clippy::cast_precision_loss)]
    let seconds = sysinfo::System::uptime() as f64;
    Ok(seconds)
}

/// The uptime on macOS: `time(NULL)` less `kern.boottime`'s seconds, as libuv's `uv_uptime` takes them.
#[cfg(target_os = "macos")]
fn uptime() -> LuteResult<f64> {
    use sysctl::Sysctl as _;
    let boot = sysctl::Ctl::new("kern.boottime")
        .and_then(|ctl| ctl.value())
        .map_err(|error| LuteError::Located(format!("libuv error: {error}")))?;
    let seconds = match boot {
        sysctl::CtlValue::Struct(bytes) => boot_seconds(&bytes),
        _ => None,
    }
    .ok_or_else(|| LuteError::Located("libuv error: kern.boottime is not a timeval".to_owned()))?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX));
    // Seconds since boot fit an f64 exactly for far longer than any machine runs.
    #[allow(clippy::cast_precision_loss)]
    Ok(now.saturating_sub(seconds) as f64)
}

/// The seconds of a `struct timeval` as the system holds it: its first field, a 64-bit `time_t`.
#[cfg(target_os = "macos")]
fn boot_seconds(timeval: &[u8]) -> Option<i64> {
    Some(i64::from_ne_bytes(timeval.get(..8)?.try_into().ok()?))
}

/// The first number in `/proc/uptime` (`"12345.67 54321.00"`), as libuv's `sscanf("%lf")` reads it.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_proc_uptime(text: &str) -> Option<f64> {
    text.split_whitespace().next()?.parse().ok()
}

/// `tmpdir()`: the folder for temporary files, as libuv's `uv_os_tmpdir` finds it, as the bytes the system holds.
#[cfg(unix)]
fn tmpdir() -> Vec<u8> {
    use std::os::unix::ffi::OsStringExt as _;
    tmpdir_from(|name| std::env::var_os(name).map(std::ffi::OsString::into_vec))
}

/// `tmpdir()` on Windows: the folder's UTF-8 form, as libuv converts it.
#[cfg(not(unix))]
fn tmpdir() -> Vec<u8> {
    tmpdir_from(|_| None)
}

/// On Unix, libuv takes the first of `TMPDIR`, `TMP`, `TEMP` and `TEMPDIR` that is set (even to nothing), else
/// `/tmp`, and drops one trailing `/` unless that is all there is. The bytes are kept as they are, UTF-8 or not.
#[cfg(unix)]
fn tmpdir_from(var: impl Fn(&str) -> Option<Vec<u8>>) -> Vec<u8> {
    let mut dir = ["TMPDIR", "TMP", "TEMP", "TEMPDIR"].into_iter().find_map(&var).unwrap_or_else(|| {
        if cfg!(target_os = "android") { b"/data/local/tmp".to_vec() } else { b"/tmp".to_vec() }
    });
    if dir.len() > 1 && dir.ends_with(b"/") {
        dir.pop();
    }
    dir
}

/// On Windows, libuv asks `GetTempPathW` and drops the trailing `\` unless the folder is a drive's root (`C:\`).
#[cfg(not(unix))]
fn tmpdir_from(_var: impl Fn(&str) -> Option<Vec<u8>>) -> Vec<u8> {
    let mut dir = std::env::temp_dir().to_string_lossy().into_owned();
    if dir.ends_with('\\') && !dir.ends_with(":\\") {
        dir.pop();
    }
    dir.into_bytes()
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
    use neoc_vm_core::mlua;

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
    fn thread_count_is_at_least_one_and_at_most_the_processors() {
        let (_lua, system) = system();
        let count: usize = call(&system, "threadCount");
        assert!(count >= 1 && count <= std::thread::available_parallelism().unwrap().get().max(1), "{count}");
    }

    /// A reader of the files of a made-up `/sys/fs/cgroup`.
    fn files(set: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |path| set.iter().find(|(name, _)| *name == path).map(|(_, text)| (*text).to_owned())
    }

    #[test]
    fn a_cgroup_v2_quota_is_scaled_by_its_cpu_weight_as_libuv_1_50_scales_it() {
        use super::{constrained, cpu_constraint};
        // Four CPUs of quota, half the default weight: libuv 1.50 gives 2 on a machine with at least four.
        let read = files(&[
            ("/sys/fs/cgroup/app/cpu.max", "400000 100000\n"),
            ("/sys/fs/cgroup/app/cpu.weight", "50\n"),
        ]);
        let constraint = cpu_constraint("0::/app\n", &read);
        assert_eq!(constrained(8, constraint), 2);
        assert_eq!(constrained(1, constraint), 1);
        // 1.5 CPUs of quota at the default weight is truncated to 1.
        let read = files(&[
            ("/sys/fs/cgroup/app/cpu.max", "150000 100000\n"),
            ("/sys/fs/cgroup/app/cpu.weight", "100\n"),
        ]);
        assert_eq!(constrained(8, cpu_constraint("0::/app\n", &read)), 1);
        // `max` is no limit, whatever the weight; double weight never raises the count above the processors.
        let read = files(&[
            ("/sys/fs/cgroup/app/cpu.max", "max 100000\n"),
            ("/sys/fs/cgroup/app/cpu.weight", "200\n"),
        ]);
        assert_eq!(constrained(8, cpu_constraint("0::/app\n", &read)), 8);
        // A missing file is no constraint.
        assert_eq!(cpu_constraint("0::/\n", files(&[])), None);
        assert_eq!(constrained(8, None), 8);
        assert_eq!(constrained(-1, None), 1);
    }

    #[test]
    fn a_cgroup_v1_quota_is_scaled_by_its_shares_as_libuv_1_50_scales_it() {
        use super::{constrained, cpu_constraint};
        let cgroup = "12:memory:/x\n4:cpu,cpuacct:/docker/abc\n0::/\n";
        // libuv takes the path after `:cpu,`, controller names and all.
        let read = files(&[
            ("/sys/fs/cgroup/cpuacct:/docker/abc/cpu.cfs_quota_us", "300000\n"),
            ("/sys/fs/cgroup/cpuacct:/docker/abc/cpu.cfs_period_us", "100000\n"),
            ("/sys/fs/cgroup/cpuacct:/docker/abc/cpu.shares", "512\n"),
        ]);
        assert_eq!(constrained(8, cpu_constraint(cgroup, &read)), 1);
        // An unlimited v1 quota (-1) brings libuv 1.50's count to 1.
        let read = files(&[
            ("/sys/fs/cgroup/cpuacct:/docker/abc/cpu.cfs_quota_us", "-1\n"),
            ("/sys/fs/cgroup/cpuacct:/docker/abc/cpu.cfs_period_us", "100000\n"),
            ("/sys/fs/cgroup/cpuacct:/docker/abc/cpu.shares", "1024\n"),
        ]);
        assert_eq!(constrained(8, cpu_constraint(cgroup, &read)), 1);
        assert_eq!(cpu_constraint("1:memory:/x\n", &read), None);
    }

    #[test]
    fn integers_are_scanned_as_sscanf_scans_them() {
        use super::scan_integer;
        assert_eq!(scan_integer("  42\n"), Some(42));
        assert_eq!(scan_integer("-1"), Some(-1));
        assert_eq!(scan_integer("12abc"), Some(12));
        assert_eq!(scan_integer("max"), None);
        assert_eq!(scan_integer("+7x"), Some(7));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_boot_time_is_the_first_eight_bytes_of_the_timeval() {
        use super::boot_seconds;
        let mut timeval = 1_700_000_000_i64.to_ne_bytes().to_vec();
        timeval.extend_from_slice(&[0; 8]);
        assert_eq!(boot_seconds(&timeval), Some(1_700_000_000));
        assert_eq!(boot_seconds(&timeval[..4]), None);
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
        let vars = |set: &'static [(&'static str, &'static [u8])]| {
            move |name: &str| set.iter().find(|(key, _)| *key == name).map(|(_, value)| value.to_vec())
        };
        assert_eq!(tmpdir_from(vars(&[])), b"/tmp");
        assert_eq!(tmpdir_from(vars(&[("TEMP", b"/var/t/"), ("TMP", b"/x")])), b"/x");
        assert_eq!(tmpdir_from(vars(&[("TEMPDIR", b"/var/t/")])), b"/var/t");
        assert_eq!(tmpdir_from(vars(&[("TMPDIR", b"/")])), b"/");
        assert_eq!(tmpdir_from(vars(&[("TMPDIR", b""), ("TMP", b"/x")])), b"");
        // Bytes that are not UTF-8 are kept, and the trailing separator still dropped.
        assert_eq!(tmpdir_from(vars(&[("TMPDIR", b"/t\xff\xfe/")])), b"/t\xff\xfe");
    }

    #[test]
    fn the_module_is_registered_at_lute_system() {
        assert!(neoc_vm_core::lute::module("system").is_some());
    }
}
