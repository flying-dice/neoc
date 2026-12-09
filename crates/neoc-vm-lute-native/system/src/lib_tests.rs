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

/// What `pcall(function)` gives: whether it succeeded, and the message it raised.
fn raised(lua: &mlua::Lua, function: mlua::Function) -> (bool, String) {
    lua.load("local f = ...; local ok, why = pcall(f); return ok, tostring(why)").call(function).unwrap()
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

#[test]
fn the_processors_are_the_systems_count() {
    assert_eq!(
        super::processors(),
        i64::try_from(std::thread::available_parallelism().unwrap().get()).unwrap()
    );
}

/// A reader of the files of a made-up `/sys/fs/cgroup`.
#[cfg(target_os = "linux")]
fn files<'a>(set: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |path| set.iter().find(|(name, _)| *name == path).map(|(_, text)| (*text).to_owned())
}

#[cfg(target_os = "linux")]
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
    let read =
        files(&[("/sys/fs/cgroup/app/cpu.max", "max 100000\n"), ("/sys/fs/cgroup/app/cpu.weight", "200\n")]);
    assert_eq!(constrained(8, cpu_constraint("0::/app\n", &read)), 8);
    // A missing file is no constraint.
    assert_eq!(cpu_constraint("0::/\n", files(&[])), None);
    assert_eq!(constrained(8, None), 8);
    assert_eq!(constrained(-1, None), 1);
}

#[cfg(target_os = "linux")]
#[test]
fn a_cgroup_v2_with_a_missing_or_unreadable_file_is_no_constraint() {
    use super::cpu_constraint;
    let quota = ("/sys/fs/cgroup/app/cpu.max", "400000 100000\n");
    // no period after the quota, no quota at all, a quota that is neither `max` nor a number
    assert_eq!(cpu_constraint("0::/app\n", files(&[("/sys/fs/cgroup/app/cpu.max", "400000\n")])), None);
    assert_eq!(cpu_constraint("0::/app\n", files(&[("/sys/fs/cgroup/app/cpu.max", "\n")])), None);
    assert_eq!(cpu_constraint("0::/app\n", files(&[("/sys/fs/cgroup/app/cpu.max", "lots 100000\n")])), None);
    // a period that is not a number, no weight file, a weight that is not a number
    assert_eq!(cpu_constraint("0::/app\n", files(&[("/sys/fs/cgroup/app/cpu.max", "400000 per\n")])), None);
    assert_eq!(cpu_constraint("0::/app\n", files(&[quota])), None);
    let weight = ("/sys/fs/cgroup/app/cpu.weight", "heavy\n");
    assert_eq!(cpu_constraint("0::/app\n", files(&[quota, weight])), None);
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
#[test]
fn a_period_of_nothing_lowers_no_count() {
    use super::{CpuConstraint, constrained};
    let constraint = CpuConstraint { quota_per_period: 100_000, period_length: 0, proportions: 1.0 };
    assert_eq!(constrained(8, Some(constraint)), 8);
}

#[cfg(target_os = "linux")]
#[test]
fn a_file_is_read_as_libuv_reads_it_into_its_buffer() {
    use super::read_limited;
    let folder = std::env::temp_dir().join(format!("neoc-system-read-limited-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let long = folder.join("long");
    std::fs::write(&long, "x".repeat(2000)).unwrap();
    assert_eq!(read_limited(long.to_str().unwrap()).unwrap().len(), 1023);
    let short = folder.join("short");
    std::fs::write(&short, b"4 \xff\n").unwrap();
    assert_eq!(read_limited(short.to_str().unwrap()).as_deref(), Some("4 \u{fffd}\n"));
    assert_eq!(read_limited(folder.join("missing").to_str().unwrap()), None);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn integers_are_scanned_as_sscanf_scans_them() {
    use super::scan_integer;
    assert_eq!(scan_integer("  42\n"), Some(42));
    assert_eq!(scan_integer("-1"), Some(-1));
    assert_eq!(scan_integer("12abc"), Some(12));
    assert_eq!(scan_integer("max"), None);
    assert_eq!(scan_integer("+7x"), Some(7));
    assert_eq!(scan_integer("99999999999999999999"), None);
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

#[cfg(target_os = "macos")]
fn timeval(seconds: i64) -> sysctl::CtlValue {
    let mut bytes = seconds.to_ne_bytes().to_vec();
    bytes.extend_from_slice(&[0; 8]);
    sysctl::CtlValue::Struct(bytes)
}

#[cfg(target_os = "macos")]
#[test]
fn the_boot_time_is_a_timeval_or_libuvs_words_for_why_not() {
    use super::boot_time;
    use sysctl::{CtlValue, SysctlError};
    assert_eq!(boot_time(|| Ok(timeval(1_700_000_000))), Ok(1_700_000_000));
    // the kernel answers with something that is not a timeval
    assert_eq!(boot_time(|| Ok(CtlValue::Struct(vec![0; 3]))), Err("kern.boottime is not a timeval".into()));
    assert_eq!(boot_time(|| Ok(CtlValue::Int(5))), Err("kern.boottime is not a timeval".into()));
    // the sandbox refuses the read: the error number is libuv's text, as `uv_uptime` returns `errno`
    let refused = || Err(SysctlError::IoError(std::io::Error::from_raw_os_error(1)));
    assert_eq!(boot_time(refused), Err("operation not permitted".into()));
    let no_number = || Err(SysctlError::IoError(std::io::Error::other("no number")));
    assert_eq!(boot_time(no_number), Err("unknown error".into()));
    assert_eq!(
        boot_time(|| Err(SysctlError::NotFound("kern.boottime".into()))),
        Err("no such file or directory".into())
    );
    assert_eq!(boot_time(|| Err(SysctlError::ExtractionError)), Err("unknown error".into()));
}

#[cfg(target_os = "macos")]
#[test]
fn the_uptime_is_the_whole_seconds_from_boot_to_now_and_a_refusal_is_raised_in_libuvs_words() {
    use super::{seconds_since, uptime_from};
    use neoc_vm_core::lute::LuteError;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let now = UNIX_EPOCH + Duration::from_millis(1_700_000_100_999);
    assert!((seconds_since(1_700_000_000, now) - 100.0).abs() < f64::EPSILON);
    assert!((uptime_from(|| Ok(timeval(1_700_000_000)), now).unwrap() - 100.0).abs() < f64::EPSILON);
    // a clock before the epoch reads as 0 seconds since it
    let before = SystemTime::UNIX_EPOCH - Duration::from_secs(5);
    assert!((seconds_since(-10, before) - 10.0).abs() < f64::EPSILON);
    let refused = || Err(sysctl::SysctlError::IoError(std::io::Error::from_raw_os_error(1)));
    match uptime_from(refused, now) {
        Err(LuteError::Located(message)) => assert_eq!(message, "libuv error: operation not permitted"),
        other => panic!("{other:?}"),
    }
}

#[cfg(target_os = "macos")]
#[test]
fn the_free_memory_is_the_free_and_speculative_pages_times_the_page_size() {
    use super::{free_memory_from, page_count};
    let counts = |name: &str| match name {
        "vm.page_free_count" => Some(1000),
        "vm.page_speculative_count" => Some(24),
        _ => None,
    };
    assert_eq!(free_memory_from(counts, 16_384), 1024 * 16_384);
    // no count to read: libuv gives 0
    assert_eq!(free_memory_from(|_| None, 16_384), 0);
    assert_eq!(free_memory_from(|name| (name == "vm.page_free_count").then_some(5), 16_384), 0);
    assert_eq!(free_memory_from(|name| (name == "vm.page_speculative_count").then_some(5), 16_384), 0);
    assert_eq!(free_memory_from(|_| Some(u64::MAX / 2), u64::MAX), u64::MAX);
    // the kernel's own counts are integers, and a name it does not have is none
    assert!(page_count("vm.page_free_count").is_some());
    assert_eq!(page_count("vm.no_such_count"), None);
    assert_eq!(page_count("kern.ostype"), None);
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
fn host_name_and_uptime_are_given() {
    let (_lua, system) = system();
    assert!(!call::<String>(&system, "hostName").is_empty());
    assert!(call::<f64>(&system, "uptime") > 0.0);
    // The folder depends on the caller's environment (the controlled cases are in a child, below), so this only
    // holds that the script's answer is the one libuv's rule gives for the environment this program has.
    #[cfg(unix)]
    {
        let found: mlua::LuaString = system.get::<mlua::Function>("tmpdir").unwrap().call(()).unwrap();
        let expected = super::tmpdir_from(|name| {
            use std::os::unix::ffi::OsStringExt as _;
            std::env::var_os(name).map(std::ffi::OsString::into_vec)
        });
        assert_eq!(found.as_bytes().as_ref(), expected.as_slice());
    }
}

#[test]
fn a_host_name_the_system_refuses_is_raised_in_libuvs_words() {
    let lua = mlua::Lua::new();
    let (ok, message) =
        raised(&lua, super::host_name(&lua, || Err("operation not permitted".into())).unwrap());
    assert!(!ok);
    assert_eq!(message, "failed to get hostname: operation not permitted");
    let (ok, name) = raised(&lua, super::host_name(&lua, || Ok("somewhere".to_owned())).unwrap());
    assert!(ok, "{name}");
    assert_eq!(name, "somewhere");
}

#[cfg(unix)]
#[test]
fn a_host_name_is_gethostnames_and_its_failure_is_libuvs_text_for_the_error() {
    use super::host_name_from;
    use nix::errno::Errno;
    assert_eq!(host_name_from(|| Ok("box.local".into())).as_deref(), Ok("box.local"));
    assert_eq!(host_name_from(|| Err(Errno::EPERM)), Err("operation not permitted".into()));
    assert_eq!(host_name_from(|| Err(Errno::EFAULT)), Err("bad address in system call argument".into()));
    assert_eq!(host_name_from(|| Err(Errno::EPIPE)), Err("broken pipe".into()));
    assert_eq!(host_name_from(|| Err(Errno::EAGAIN)), Err("resource temporarily unavailable".into()));
    assert_eq!(super::host_name_now().unwrap(), host_name_from(nix::unistd::gethostname).unwrap());
}

#[cfg(target_os = "linux")]
#[test]
fn proc_uptime_keeps_its_fraction() {
    assert_eq!(super::parse_proc_uptime("12345.67 54321.00\n"), Some(12345.67));
    assert_eq!(super::parse_proc_uptime(""), None);
    assert_eq!(super::parse_proc_uptime("soon"), None);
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
    assert_eq!(tmpdir_from(vars(&[("TMPDIR", b"/a//")])), b"/a/");
    // Bytes that are not UTF-8 are kept, and the trailing separator still dropped.
    assert_eq!(tmpdir_from(vars(&[("TMPDIR", b"/t\xff\xfe/")])), b"/t\xff\xfe");
}

/// The variable that marks the child process of [`the_tmpdir_a_script_sees_is_the_one_in_the_environment`].
#[cfg(unix)]
const CHILD: &str = "NEOC_SYSTEM_TEST_TMPDIR_CHILD";

/// In a child: prints what `system.tmpdir()` gives, with the environment the parent set.
#[cfg(unix)]
#[test]
#[ignore = "run in a child process by the_tmpdir_a_script_sees_is_the_one_in_the_environment"]
fn tmpdir_child() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let (lua, system) = system();
    let found: mlua::LuaString = system.get::<mlua::Function>("tmpdir").unwrap().call(()).unwrap();
    println!("[{}]", found.to_str().unwrap());
    drop(lua);
}

/// The test program runs again with the variables `tmpdir` reads set as the case says (and no others), so what the
/// caller's own environment holds cannot change the answer.
#[cfg(unix)]
#[test]
fn the_tmpdir_a_script_sees_is_the_one_in_the_environment() {
    let ask = |set: &[(&str, &str)]| {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child
            .args(["--exact", "tests::tmpdir_child", "--ignored", "--nocapture", "--test-threads=1"])
            .env_clear()
            .env(CHILD, "1");
        child.envs(set.iter().copied());
        let out = child.output().unwrap();
        assert!(out.status.success());
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let start = text.find('[').unwrap() + 1;
        text[start..text.find(']').unwrap()].to_owned()
    };
    assert_eq!(ask(&[]), "/tmp");
    assert_eq!(ask(&[("TMP", "/scratch")]), "/scratch");
    assert_eq!(ask(&[("TMPDIR", "/a/"), ("TMP", "/b"), ("TEMP", "/c"), ("TEMPDIR", "/d")]), "/a");
    assert_eq!(ask(&[("TEMP", "/c/"), ("TEMPDIR", "/d")]), "/c");
    assert_eq!(ask(&[("TEMPDIR", "/d//")]), "/d/");
    // A variable set to nothing is the answer, as libuv takes it: it does not fall through to the next.
    assert_eq!(ask(&[("TMPDIR", ""), ("TMP", "/b")]), "");
}

#[test]
fn the_module_is_registered_at_lute_system() {
    assert!(neoc_vm_core::lute::module("system").is_some());
}

#[cfg(unix)]
#[test]
fn a_uname_the_system_refuses_gives_empty_names_as_lute_reads_its_zeroed_buffer() {
    use super::{names_from, uname};
    use nix::errno::Errno;
    assert_eq!(names_from(|| Err(Errno::EPERM)), (String::new(), String::new()));
    assert_eq!(
        names_from(|| Ok(("Linux".into(), "x86_64".into()))),
        ("Linux".to_owned(), "x86_64".to_owned())
    );
    let (os, arch) = uname();
    assert!(!os.is_empty() && !arch.is_empty());
}

/// On Windows `tmpdir` is `GetTempPathW`'s folder with its trailing `\` dropped unless it is a drive's root, where the
/// program's own `TMP`/`TEMP` are what that call reads (Lute on Windows answered the same folder when measured).
#[cfg(not(unix))]
#[test]
fn tmpdir_on_windows_is_the_temp_folder_without_its_trailing_backslash() {
    use super::tmpdir;
    let dir = String::from_utf8(tmpdir()).unwrap();
    let expected = std::env::temp_dir().to_string_lossy().into_owned();
    assert_eq!(dir, expected.strip_suffix('\\').filter(|rest| !rest.ends_with(':')).unwrap_or(&expected));
    assert!(!dir.is_empty());
    let (_lua, system) = system();
    assert_eq!(call::<mlua::LuaString>(&system, "tmpdir").as_bytes().as_ref(), dir.as_bytes());
}

/// On Windows the system is `Windows_NT` and the machine is the processor's architecture as libuv names it.
#[cfg(not(unix))]
#[test]
fn the_names_on_windows_are_windows_nt_and_libuvs_architecture() {
    use super::{uname, windows_machine};
    let (os, arch) = uname();
    assert_eq!(os, "Windows_NT");
    assert_eq!(arch, windows_machine(std::env::consts::ARCH));
    for (rust, libuv) in
        [("x86_64", "x86_64"), ("aarch64", "arm64"), ("x86", "i686"), ("arm", "arm"), ("riscv64", "unknown")]
    {
        assert_eq!(windows_machine(rust), libuv);
    }
}

/// `GetTempPathW` ends the folder in `\`: it is dropped, except from a drive's root.
#[cfg(not(unix))]
#[test]
fn the_trailing_backslash_of_the_temp_folder_is_dropped_except_from_a_drive_root() {
    use super::windows_tmpdir;
    assert_eq!(windows_tmpdir("C:\\Users\\x\\Temp\\".to_owned()), "C:\\Users\\x\\Temp");
    assert_eq!(windows_tmpdir("C:\\Users\\x\\Temp".to_owned()), "C:\\Users\\x\\Temp");
    assert_eq!(windows_tmpdir("C:\\".to_owned()), "C:\\");
}
