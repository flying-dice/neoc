//! `@lute/system`, as Lute's `lute/system/src/system.cpp` builds it (`luteopen_system`): a read-only table.
//!
//! Each value is what Lute's C++ gives, read from the source libuv 1.50 reads, where Lute's code differs from its
//! `.luau` definitions: `os` is uname's system name (`Darwin`), memory is in MiB, not bytes. Only what neoc implements
//! is in the table; `cpus` is absent until it is built, not imitated: Lute's per-processor times come from a Mach call
//! on macOS that no safe Rust API offers.

use neoc_vm_core::lute::{LuteError, LuteResult, function};
use neoc_vm_core::mlua::{self, Function, Lua, Table};

#[cfg(unix)]
mod uv;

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
    system.raw_set("hostName", host_name(lua, host_name_now)?)?;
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
    u32::try_from(processors().max(1)).unwrap_or(u32::MAX)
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
#[cfg(target_os = "linux")]
#[derive(Clone, Copy, Debug, PartialEq)]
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
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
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
    // coverage-unit-only: the cgroup v1 reading runs in the built binary only on a host whose cgroups are v1, where
    // `--cpus` and `--cpu-shares` reach it, and a scenario cannot choose the host's cgroup version or put a
    // `/proc/self/cgroup` of its own in a container without a file on the Docker daemon's side (and a v1 file
    // tree at `/sys/fs/cgroup`, which is read-only). On a v2 host (cgroup v2 is read by the lines above) only
    // the unit test reaches it. Each of its lines carries this marker. Unit test: `tests::a_cgroup_v1_quota_is_scaled_by_its_shares_as_libuv_1_50_scales_it`
    let start = cgroup.find(":cpu,")? + ":cpu,".len();
    // coverage-unit-only: as above (a cgroup v1 host only). Unit test: `tests::a_cgroup_v1_quota_is_scaled_by_its_shares_as_libuv_1_50_scales_it`
    let group = cgroup[start..].split('\n').next().unwrap_or_default();
    // coverage-unit-only: as above (a cgroup v1 host only). Unit test: `tests::a_cgroup_v1_quota_is_scaled_by_its_shares_as_libuv_1_50_scales_it`
    let quota_per_period = v1_number(&read, group, "cpu.cfs_quota_us")?;
    // coverage-unit-only: as above (a cgroup v1 host only). Unit test: `tests::a_cgroup_v1_quota_is_scaled_by_its_shares_as_libuv_1_50_scales_it`
    let period_length = v1_number(&read, group, "cpu.cfs_period_us")?;
    #[allow(clippy::cast_precision_loss)]
    // coverage-unit-only: as above (a cgroup v1 host only). Unit test: `tests::a_cgroup_v1_quota_is_scaled_by_its_shares_as_libuv_1_50_scales_it`
    let proportions = v1_number(&read, group, "cpu.shares")? as f64 / 1024.0;
    // coverage-unit-only: as above (a cgroup v1 host only). Unit test: `tests::a_cgroup_v1_quota_is_scaled_by_its_shares_as_libuv_1_50_scales_it`
    Some(CpuConstraint { quota_per_period, period_length, proportions })
}

/// The integer in a cgroup v1 group's file `name`, read as libuv reads it.
#[cfg(target_os = "linux")]
fn v1_number(read: &impl Fn(&str) -> Option<String>, group: &str, name: &str) -> Option<i64> {
    // coverage-unit-only: as above (a cgroup v1 host only). Unit test: `tests::a_cgroup_v1_quota_is_scaled_by_its_shares_as_libuv_1_50_scales_it`
    scan_integer(&read(&format!("/sys/fs/cgroup/{group}/{name}"))?)
}

/// The integer at the start of `text`, as `sscanf("%lld")` reads it: leading white space, an optional sign, then
/// digits, stopping at the first other character. `None` when there are no digits.
#[cfg(target_os = "linux")]
fn scan_integer(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let negative = text.starts_with('-');
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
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
    let page = u64::try_from(rustix::param::page_size()).unwrap_or(0);
    free_memory_from(page_count, page)
}

/// The free memory in bytes with `count` reading each page count and `page` the page size: 0 unless both counts are
/// there.
#[cfg(target_os = "macos")]
fn free_memory_from(count: impl Fn(&str) -> Option<u64>, page: u64) -> u64 {
    let (Some(free), Some(speculative)) = (count("vm.page_free_count"), count("vm.page_speculative_count"))
    else {
        return 0;
    };
    (free + speculative).saturating_mul(page)
}

/// A kernel page count: the sysctl `name`'s value, an integer however the kernel types it.
#[cfg(target_os = "macos")]
fn page_count(name: &str) -> Option<u64> {
    use sysctl::Sysctl as _;
    sysctl::Ctl::new(name).and_then(|ctl| ctl.value_string()).ok().and_then(|text| text.parse().ok())
}

/// `hostName()`: the machine's host name, as libuv's `uv_os_gethostname` gives it (`gethostname`), and Lute's
/// `luaL_error` when the system refuses. `read` reads the name, and gives libuv's text for why not.
fn host_name(lua: &Lua, read: fn() -> Result<String, String>) -> mlua::Result<Function> {
    function(lua, move |_, ()| {
        read().map_err(|why| LuteError::Located(format!("failed to get hostname: {why}")))
    })
}

/// The host name: `gethostname`'s on Unix, and libuv's text for its error when the system refuses (a sandbox, a
/// seccomp filter).
#[cfg(unix)]
fn host_name_now() -> Result<String, String> {
    host_name_from(nix::unistd::gethostname)
}

/// The host name `read` gives, and libuv's text for the error number it fails with.
#[cfg(unix)]
fn host_name_from(read: impl FnOnce() -> nix::Result<std::ffi::OsString>) -> Result<String, String> {
    read().map(|name| name.to_string_lossy().into_owned()).map_err(|errno| uv::strerror(errno as i32))
}

/// The host name on Windows, the computer's DNS host name.
#[cfg(not(unix))]
fn host_name_now() -> Result<String, String> {
    sysinfo::System::host_name().ok_or_else(|| "the system gave none".to_owned())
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
    uptime_from(
        || sysctl::Ctl::new("kern.boottime").and_then(|ctl| ctl.value()),
        std::time::SystemTime::now(),
    )
}

/// The uptime at `now` from the boot time `read` reads, and Lute's `luaL_error` with libuv's text when it cannot.
#[cfg(target_os = "macos")]
fn uptime_from(
    read: impl FnOnce() -> Result<sysctl::CtlValue, sysctl::SysctlError>,
    now: std::time::SystemTime,
) -> LuteResult<f64> {
    let boot = boot_time(read).map_err(|why| LuteError::Located(format!("libuv error: {why}")))?;
    Ok(seconds_since(boot, now))
}

/// The seconds `kern.boottime` holds, with `read` reading it; on failure libuv's text for the error the system gave
/// (`uv_uptime` returns `errno`), as Lute words it.
#[cfg(target_os = "macos")]
fn boot_time(read: impl FnOnce() -> Result<sysctl::CtlValue, sysctl::SysctlError>) -> Result<i64, String> {
    match read() {
        Ok(sysctl::CtlValue::Struct(bytes)) => boot_seconds(&bytes).ok_or_else(|| NOT_A_TIMEVAL.to_owned()),
        // coverage-unit-only: the kernel answers `kern.boottime` with a `struct timeval` or an error number, and no
        // sandbox profile makes it answer with another type. Unit test:
        // `tests::the_boot_time_is_a_timeval_or_libuvs_words_for_why_not`
        Ok(_) => Err(NOT_A_TIMEVAL.to_owned()),
        Err(sysctl::SysctlError::IoError(error)) => {
            Err(error.raw_os_error().map_or_else(|| UNKNOWN.to_owned(), uv::strerror))
        }
        // coverage-unit-only: `kern.boottime` is a name every macOS kernel has, so no condition set up from outside
        // makes the lookup of the name fail. Unit test: `tests::the_boot_time_is_a_timeval_or_libuvs_words_for_why_not`
        Err(sysctl::SysctlError::NotFound(_)) => Err(uv::strerror(rustix::io::Errno::NOENT.raw_os_error())),
        // coverage-unit-only: the `sysctl` crate's other errors (a short read, a value of the wrong type) are its own
        // checks of what the kernel returned, which no condition set up from outside makes fail for `kern.boottime`.
        // Unit test: `tests::the_boot_time_is_a_timeval_or_libuvs_words_for_why_not`
        Err(_) => Err(UNKNOWN.to_owned()),
    }
}

/// What libuv says of an error it has no name for.
#[cfg(target_os = "macos")]
const UNKNOWN: &str = "unknown error";

/// What `kern.boottime` gives when the kernel answers with anything but a `struct timeval`.
#[cfg(target_os = "macos")]
const NOT_A_TIMEVAL: &str = "kern.boottime is not a timeval";

/// The seconds from `boot` to `now`, whole, as libuv's `uv_uptime` takes them; none before the epoch.
#[cfg(target_os = "macos")]
fn seconds_since(boot: i64, now: std::time::SystemTime) -> f64 {
    let now = now
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX));
    // Seconds since boot fit an f64 exactly for far longer than any machine runs.
    #[allow(clippy::cast_precision_loss)]
    let seconds = now.saturating_sub(boot) as f64;
    seconds
}

/// The seconds of a `struct timeval` as the system holds it: its first field, a 64-bit `time_t`.
#[cfg(target_os = "macos")]
fn boot_seconds(timeval: &[u8]) -> Option<i64> {
    Some(i64::from_ne_bytes(timeval.get(..8)?.try_into().ok()?))
}

/// The first number in `/proc/uptime` (`"12345.67 54321.00"`), as libuv's `sscanf("%lf")` reads it.
#[cfg(target_os = "linux")]
fn parse_proc_uptime(text: &str) -> Option<f64> {
    text.split_whitespace().next()?.parse().ok()
}

/// `tmpdir()`: the folder for temporary files, as libuv's `uv_os_tmpdir` finds it, as the bytes the system holds. It
/// reads the program's own environment, which `@lute/process`'s `env` writes do not reach (a known difference from
/// Lute, whose `env` calls `setenv`).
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
    windows_tmpdir(std::env::temp_dir().to_string_lossy().into_owned()).into_bytes()
}

/// The folder as `GetTempPathW` gives it, less its trailing `\` unless it is a drive's root (`C:\`).
#[cfg(not(unix))]
fn windows_tmpdir(mut dir: String) -> String {
    if dir.ends_with('\\') && !dir.ends_with(":\\") {
        dir.pop();
    }
    dir
}

/// The system's name and machine, as libuv's `uv_os_uname` gives them to Lute: `uname`'s `sysname` and `machine` on
/// Unix (`Darwin` and `arm64`, `Linux` and `x86_64`).
#[cfg(unix)]
fn uname() -> (String, String) {
    names_from(|| {
        nix::sys::utsname::uname().map(|name| {
            (name.sysname().to_string_lossy().into_owned(), name.machine().to_string_lossy().into_owned())
        })
    })
}

/// The names `read` gives. When the system refuses (a sandbox, a seccomp filter) Lute's `lute_system` does not look at
/// the result of `uv_os_uname` and reads the zeroed buffer: both names are empty.
#[cfg(unix)]
fn names_from(read: impl FnOnce() -> nix::Result<(String, String)>) -> (String, String) {
    read().unwrap_or_default()
}

/// On Windows, libuv names the system `Windows_NT` and the machine by the processor's architecture (`x86_64`,
/// `arm64`, `i686`, `arm`). neoc reads the architecture it was built for, which is the processor's unless the program
/// runs emulated.
#[cfg(not(unix))]
fn uname() -> (String, String) {
    ("Windows_NT".to_owned(), windows_machine(std::env::consts::ARCH).to_owned())
}

/// libuv's name for a Windows processor architecture (Rust's name for it in, the machine out).
#[cfg(not(unix))]
fn windows_machine(arch: &str) -> &'static str {
    match arch {
        "x86_64" => "x86_64",
        "aarch64" => "arm64",
        "x86" => "i686",
        "arm" => "arm",
        _ => "unknown",
    }
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
