//! Unit tests of `lib.rs`: the calls, the errors in libuv's words, and the failures only the system causes,
//! through seams.

use super::{mlua, open};

/// The calls of `fs` wait, as Lute's yield: a chunk runs to its end on a runtime of its own.
trait Blocking {
    fn exec_now(self) -> mlua::Result<()>;
    fn eval_now<T: mlua::FromLuaMulti>(self) -> mlua::Result<T>;
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
}

impl Blocking for mlua::chunk::Chunk<'_> {
    fn exec_now(self) -> mlua::Result<()> {
        runtime().block_on(self.exec_async())
    }

    fn eval_now<T: mlua::FromLuaMulti>(self) -> mlua::Result<T> {
        runtime().block_on(self.eval_async())
    }
}

/// A Lua with `fs` and a scratch folder `dir` that is empty and removed at the end by the script itself.
fn lua(name: &str) -> (mlua::Lua, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("neoc-lute-fs-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let lua = mlua::Lua::new();
    lua.globals().set("fs", open(&lua).unwrap()).unwrap();
    lua.globals().set("dir", dir.to_string_lossy().into_owned()).unwrap();
    (lua, dir)
}

/// What a `pcall` around `code` (one line of `main.luau`) catches: always a string, as Lute raises it.
fn caught(lua: &mlua::Lua, code: &str) -> String {
    let (kind, message): (String, String) = lua
        .load(format!(
            "local ok, e = pcall(function() {code} end) assert(not ok, 'no error: ' .. {code:?}) return typeof(e), e"
        ))
        .set_name("@main.luau")
        .eval_now()
        .unwrap();
    assert_eq!(kind, "string", "{code}");
    message
}

#[test]
fn the_table_is_read_only_and_holds_only_what_is_built() {
    let lua = mlua::Lua::new();
    let fs = open(&lua).unwrap();
    assert!(fs.is_readonly());
    for name in [
        "open", "read", "write", "close", "remove", "stat", "exists", "type", "link", "symlink", "copy",
        "mkdir", "listdir", "rmdir", "watch",
    ] {
        assert!(fs.get::<mlua::Function>(name).is_ok(), "{name}");
    }
    assert!(fs.get::<mlua::Value>("readIntoBuffer").unwrap().is_nil(), "the pinned Lute has none");
}

#[test]
fn a_file_is_written_read_and_measured() {
    let (lua, dir) = lua("roundtrip");
    lua.load(
        r#"
        local file = dir .. "/a.txt"
        local h = fs.open(file, "w+")
        fs.write(h, "abc")
        fs.close(h)
        assert(fs.stat(file).size == 3 and fs.stat(file).type == "file")
        assert(fs.stat(file).permissions.readonly == false)
        local r = fs.open(file)
        assert(fs.read(r) == "abc")
        fs.close(r)
        assert(fs.exists(file) and not fs.exists(dir .. "/none"))
        fs.remove(file)
        assert(not fs.exists(file))
    "#,
    )
    .exec_now()
    .unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn modes_open_as_lute_opens_them() {
    let (lua, dir) = lua("modes");
    let path = dir.to_string_lossy();
    // `x` makes the file and the handle can only read; `a` does not create; `x` refuses an existing file.
    let e = caught(&lua, r#"local h = fs.open(dir .. "/x", "x"); fs.write(h, "no")"#);
    assert_eq!(e, "Error writing file: bad file descriptor");
    let e = caught(&lua, r#"fs.open(dir .. "/x", "x")"#);
    assert_eq!(e, format!("Error opening file {path}/x: file already exists"));
    let e = caught(&lua, r#"fs.open(dir .. "/none", "a")"#);
    assert_eq!(e, format!("Error opening file {path}/none: no such file or directory"));
    let e = caught(&lua, r#"fs.open(dir .. "/x", "q")"#);
    assert_eq!(e, "main.luau:1: Error decoding mode: q\n");
    lua.load(
        r#"
        local h = fs.open(dir .. "/a", "w") fs.write(h, "one") fs.close(h)
        h = fs.open(dir .. "/a", "a") fs.write(h, "two") fs.close(h)
        h = fs.open(dir .. "/a", "r+") assert(fs.read(h) == "onetwo") fs.close(h)
    "#,
    )
    .exec_now()
    .unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

/// What libuv refuses is caught as Lute's message alone; a bad argument as `luaL_error`'s, after the calling line.
#[test]
fn errors_are_lutes_strings() {
    let (lua, dir) = lua("errors");
    let path = dir.to_string_lossy();
    assert_eq!(
        caught(&lua, r#"fs.open(dir .. "/none")"#),
        format!("Error opening file {path}/none: no such file or directory")
    );
    let usable: String = lua
        .load(r#"local _, e = pcall(fs.open, dir .. "/none") return e:match("no such file") or "?""#)
        .eval_now()
        .unwrap();
    assert_eq!(usable, "no such file", "a script can read the message with string functions");
    assert_eq!(
        caught(&lua, "fs.mkdir(dir)"),
        format!("Error creating directory {path}: file already exists")
    );
    assert_eq!(caught(&lua, "fs.open()"), "main.luau:1: Error: no file supplied\n");
    assert_eq!(caught(&lua, "fs.remove(1, 2)"), "main.luau:1: Error: too many arguments supplied\n");
    assert_eq!(
        caught(&lua, "fs.stat(nil)"),
        "main.luau:1: invalid argument #1 to 'stat' (string expected, got nil)"
    );
    assert_eq!(caught(&lua, "fs.stat()"), "main.luau:1: missing argument #1 to 'stat' (string expected)");
    assert_eq!(caught(&lua, "fs.read(1)"), "main.luau:1: Error: expected file handle");
    let e = caught(&lua, r#"local h = fs.open(dir .. "/c", "w") fs.close(h) fs.close(h)"#);
    assert_eq!(e, "main.luau:1: File handle is already closed");
    let e = caught(&lua, r#"local h = fs.open(dir .. "/c") fs.close(h) fs.read(h)"#);
    assert_eq!(e, "main.luau:1: File handle is closed");
    // called by `pcall` itself, `luaL_error` has no Luau line to name
    let direct: String = lua.load("local _, e = pcall(fs.open) return e").eval_now().unwrap();
    assert_eq!(direct, "Error: no file supplied\n");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn folders_links_and_copies() {
    let (lua, dir) = lua("folders");
    lua.load(
        r#"
        fs.mkdir(dir .. "/sub")
        local h = fs.open(dir .. "/b.txt", "w") fs.write(h, "content") fs.close(h)
        fs.link(dir .. "/b.txt", dir .. "/hard")
        fs.copy(dir .. "/b.txt", dir .. "/copy")
        fs.symlink("b.txt", dir .. "/soft")
        h = fs.open(dir .. "/soft") assert(fs.read(h) == "content") fs.close(h)
        h = fs.open(dir .. "/copy") assert(fs.read(h) == "content") fs.close(h)
        assert(fs.type(dir .. "/soft") == "file" and fs.type(dir .. "/sub") == "dir")
        local names, types = {}, {}
        for _, entry in fs.listdir(dir) do names[#names + 1] = entry.name types[entry.name] = entry.type end
        assert(table.concat(names, ",") == "b.txt,copy,hard,soft,sub", table.concat(names, ","))
        assert(types.soft == "link" and types.sub == "dir" and types["b.txt"] == "file")
    "#,
    )
    .exec_now()
    .unwrap();
    let path = dir.to_string_lossy();
    assert_eq!(
        caught(&lua, "fs.rmdir(dir)"),
        format!("Error removing directory {path}: directory not empty")
    );
    lua.load(r#"fs.rmdir(dir .. "/sub")"#).exec_now().unwrap();
    let e = caught(&lua, r#"fs.link(dir .. "/none", dir .. "/x")"#);
    assert_eq!(
        e,
        format!("link: Error creating link from {path}/none to {path}/x: no such file or directory")
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// As libuv's `uv_fs_copyfile`: a file copied onto itself, by one path twice or through a hard link, is left
/// whole, and the copy succeeds.
#[test]
fn a_file_copied_onto_itself_keeps_its_contents() {
    let (lua, dir) = lua("same-file");
    lua.load(
        r#"
        local file = dir .. "/data.txt"
        local h = fs.open(file, "w") fs.write(h, "precious") fs.close(h)
        fs.copy(file, file)
        fs.link(file, dir .. "/alias")
        fs.copy(file, dir .. "/alias")
        fs.copy(dir .. "/alias", file)
        h = fs.open(file) local read = fs.read(h) fs.close(h)
        assert(read == "precious", read)
        assert(fs.stat(file).size == 8)
    "#,
    )
    .exec_now()
    .unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

/// A copy replaces what the destination held, takes the source's mode, and a failed one leaves nothing behind.
#[cfg(unix)]
#[test]
fn a_copy_replaces_the_destination_with_the_sources_bytes_and_mode() {
    use std::os::unix::fs::PermissionsExt as _;
    let (lua, dir) = lua("copy-replace");
    std::fs::write(dir.join("src"), "new").unwrap();
    std::fs::set_permissions(dir.join("src"), std::fs::Permissions::from_mode(0o640)).unwrap();
    std::fs::write(dir.join("dst"), "a much longer old text").unwrap();
    lua.load(r#"fs.copy(dir .. "/src", dir .. "/dst")"#).exec_now().unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("dst")).unwrap(), "new");
    assert_eq!(std::fs::metadata(dir.join("dst")).unwrap().permissions().mode() & 0o777, 0o640);
    let path = dir.to_string_lossy();
    assert_eq!(
        caught(&lua, r#"fs.copy(dir .. "/none", dir .. "/made")"#),
        format!("copy: Error copying file from {path}/none to {path}/made: no such file or directory")
    );
    assert!(!dir.join("made").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

/// A file's times are `@lute/time` durations since the epoch, as Lute's `stat` gives them.
#[test]
fn stat_gives_the_times_as_durations() {
    let (lua, dir) = lua("times");
    lua.globals().set("time", neoc_vm_lute_time::open(&lua).unwrap()).unwrap();
    lua.load(
        r#"
        local file = dir .. "/t.txt"
        local h = fs.open(file, "w") fs.write(h, "x") fs.close(h)
        local m = fs.stat(file)
        for _, name in { "created", "accessed", "modified" } do
            assert(typeof(m[name]) == "duration", name)
            assert(m[name]:toSeconds() > 1e9, name)
        end
        assert(tostring(m.modified):match("^%d+%.%d+$"))
        assert(math.abs(m.modified:toSeconds() - os.time()) < 60)
    "#,
    )
    .exec_now()
    .unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

/// An engine as `neoc run` makes one, with `fs`, the scratch folder `dir` and `defer(f)`, which queues `f` on the
/// scheduler.
fn scheduled(name: &str) -> (mlua::Lua, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("neoc-lute-fs-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let lua = neoc_vm_core::make_engine().unwrap();
    lua.globals().set("fs", open(&lua).unwrap()).unwrap();
    lua.globals().set("dir", dir.to_string_lossy().into_owned()).unwrap();
    let defer = lua
        .create_function(|lua, body: mlua::Function| {
            neoc_vm_core::scheduler::defer(lua, body, mlua::MultiValue::new()).map(drop)
        })
        .unwrap();
    lua.globals().set("defer", defer).unwrap();
    (lua, dir)
}

/// Run `code` as `neoc run` runs a script: on the scheduler, until no work is left. A run still going after a
/// minute fails the test rather than hanging it (each of these runs ends in well under a second), and so does a
/// thread that raised with nothing waiting for it (a callback), which the run reports without returning.
fn run_scheduled(lua: &mlua::Lua, code: &str) {
    let raised = run_scheduled_within(lua, code, std::time::Duration::from_secs(60));
    let raised = raised.expect("the run ended within a minute");
    assert!(!raised, "a thread of the run raised (said above)");
}

/// Run `code` on the scheduler until no work is left or `deadline` passes: [`run_scheduled_until`].
fn run_scheduled_within(lua: &mlua::Lua, code: &str, deadline: std::time::Duration) -> Option<bool> {
    // made when first polled: a timer needs the runtime, which the run builds
    run_scheduled_until(lua, code, async move { tokio::time::sleep(deadline).await })
}

/// Run `code` on the scheduler until no work is left or `stop` resolves. Whether a thread raised with nothing
/// waiting for it, as `neoc run` asks to choose its exit status; `None` when `stop` came first. The runtime is
/// then shut down within a second: dropping it would wait for ever for a blocking call still at work.
fn run_scheduled_until(lua: &mlua::Lua, code: &str, stop: impl Future<Output = ()>) -> Option<bool> {
    let main = lua.load(code).set_name("@main.luau").into_function().unwrap();
    let run = neoc_vm_core::scheduler::Scheduler::run(lua, main);
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    let Some(ran) = runtime.block_on(async {
        tokio::select! {
            ran = run => Some(ran),
            () = stop => None,
        }
    }) else {
        runtime.shutdown_timeout(std::time::Duration::from_secs(1));
        return None;
    };
    ran.unwrap();
    Some(lua.app_data_ref::<neoc_vm_core::scheduler::Scheduler>().unwrap().had_task_errors())
}

/// [`run_scheduled_within`]'s deadline fires, and not before: a run a watch keeps open for good (nothing in the
/// folder changes, and the callback never closes it) is reported once the deadline has passed, so a stalled test
/// fails, not hangs. Should the deadline never fire, a watchdog shuts the engine down after 10 s, which ends the
/// run as finished, and the test fails.
#[test]
fn a_scheduled_run_that_never_ends_is_reported_at_its_deadline() {
    let (lua, dir) = scheduled("never-ends");
    let life = neoc_vm_core::Life::of(&lua);
    let (reported, report) = std::sync::mpsc::channel::<()>();
    let watchdog = std::thread::spawn(move || {
        let waited_out = report.recv_timeout(std::time::Duration::from_secs(10)).is_err();
        waited_out.then(|| life.shutdown()).is_some()
    });
    let deadline = std::time::Duration::from_millis(200);
    let started = std::time::Instant::now();
    let ended = run_scheduled_within(&lua, "held = fs.watch(dir, function() end)", deadline);
    let took = started.elapsed();
    let _ = reported.send(());
    assert!(!watchdog.join().unwrap(), "the deadline never fired: the watchdog ended the run");
    assert_eq!(ended, None);
    assert!(took >= deadline, "the run was reported after {took:?}, before its {deadline:?} deadline");
    lua.load("held:close()").exec().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

/// A run stopped while a call is blocked in the system is reported, not waited for as dropping the runtime
/// would. The script reads a FIFO to its end; a writer thread opens it (retrying a non-blocking open until a
/// reader is there), then writes 4 MiB, far more than a pipe holds, so the read is under way in the blocking
/// pool, where it stays while the writer is open. Only then is the run stopped. The writer closes once the run is
/// reported, or after 10 s whatever happens, so the read always ends: a run that waited for it fails the test, it
/// does not hang it.
#[cfg(unix)]
#[test]
fn a_run_stopped_during_a_blocking_call_is_reported_not_waited_for() {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt as _;
    let (lua, dir) = scheduled("deadline");
    let pipe = dir.join("pipe");
    assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    let (reading, stop) = tokio::sync::oneshot::channel::<()>();
    let (reported, report) = std::sync::mpsc::channel::<()>();
    let writer = std::thread::spawn(move || {
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(10);
        // a millisecond's wait, which wrote nothing
        let pause = || {
            std::thread::sleep(std::time::Duration::from_millis(1));
            0
        };
        let nonblock = i32::try_from(rustix::fs::OFlags::NONBLOCK.bits()).unwrap();
        let mut open = std::fs::OpenOptions::new();
        open.write(true).custom_flags(nonblock);
        // a non-blocking open for writing fails until a reader has the FIFO open
        let mut w = None;
        while w.is_none() && std::time::Instant::now() < limit {
            pause();
            w = open.open(&pipe).ok();
        }
        let mut w = w.expect("a reader opened the FIFO");
        let (chunk, mut written) = (vec![b'x'; 65536], 0);
        while written < 4 << 20 && std::time::Instant::now() < limit {
            written += w.write(&chunk).unwrap_or_else(|_| pause());
        }
        let _ = reading.send(());
        let waited_out = report.recv_timeout(std::time::Duration::from_secs(10)).is_err();
        drop(w);
        (written, waited_out)
    });
    let code = r#"local r = fs.open(dir .. "/pipe", "r") fs.read(r)"#;
    // a writer that gave up drops its sender, which stops the run too; its panic is the one the test reports
    let ended = run_scheduled_until(&lua, code, async {
        let _ = stop.await;
    });
    let _ = reported.send(());
    let (written, waited_out) = writer.join().unwrap();
    assert!(written >= 4 << 20, "the read took {written} bytes before the run was stopped");
    assert_eq!(ended, None);
    assert!(!waited_out, "the run was reported only once the writer let the blocked read go");
    std::fs::remove_dir_all(dir).unwrap();
}

/// The script `a_watcher_calls_back_until_it_is_closed` runs: the callback records each name, checks the event,
/// and closes the watch when it is told of `watched.txt`. `first.txt`, which the script writes first when
/// `first` is set, makes the callback raise after it has recorded the name.
const WATCH: &str = r#"
    seen = {}
    local handle
    handle = fs.watch(dir, function(name, event)
        table.insert(seen, name)
        assert(name ~= "first.txt", "a malformed event")
        assert(type(event.change) == "boolean" and type(event.rename) == "boolean")
        assert(event.change or event.rename)
        if name == "watched.txt" then handle:close() end
    end)
    assert(typeof(handle) == "WatchHandle")
    if first then
        local h = fs.open(dir .. "/first.txt", "w") fs.close(h)
    end
    local h = fs.open(dir .. "/watched.txt", "w") fs.write(h, "hi") fs.close(h)
"#;

/// A callback that raises fails the run's check even when a later event closes the watch and every name is one
/// the test accepts: the run reports the failure, it does not return it.
#[test]
fn a_watch_callback_that_raised_is_seen_after_the_run() {
    let (lua, dir) = scheduled("watch-raised");
    lua.globals().set("first", true).unwrap();
    let raised = run_scheduled_within(&lua, WATCH, std::time::Duration::from_secs(60));
    assert_eq!(raised, Some(true));
    let seen: Vec<String> = lua.load("return seen").eval().unwrap();
    assert!(seen.iter().any(|name| name == "first.txt"), "{seen:?}");
    assert!(seen.iter().any(|name| name == "watched.txt"), "{seen:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// `watch` calls its callback on a thread of its own with the entry's name and what happened, and keeps the run
/// alive until it is closed. The callback closes the watch when it is told of the file it waits for; the only
/// other name it may be given is the watched folder's own: on macOS, `FSEvents` can report the folder's creation,
/// made just before the watch began, and Lute (libuv's `FSEvents` backend) passes that on under the folder's name
/// as neoc does (`.issues/macos/fsevents-reports-a-folder-made-just-before-it-is-watched.md`). No callback may
/// raise ([`run_scheduled`] checks).
#[test]
fn a_watcher_calls_back_until_it_is_closed() {
    let (lua, dir) = scheduled("watch");
    run_scheduled(&lua, WATCH);
    let seen: Vec<String> = lua.load("return seen").eval().unwrap();
    let folder = dir.file_name().unwrap().to_string_lossy().into_owned();
    assert!(seen.iter().any(|name| name == "watched.txt"), "{seen:?}");
    assert!(seen.iter().all(|name| name == "watched.txt" || *name == folder), "{folder}: {seen:?}");
    let e: String = lua.load("local ok, e = pcall(fs.watch, dir) return e").eval().unwrap();
    assert_eq!(e, "missing argument #2 to 'watch' (function expected)");
    std::fs::remove_dir_all(dir).unwrap();
}

/// A call waits without holding the VM: a script that opens a FIFO to read while a deferred thread opens it to
/// write goes on (it hung while `fs` ran in the call).
#[cfg(unix)]
#[test]
fn a_fifo_read_waits_for_the_writer_thread() {
    let (lua, dir) = scheduled("fifo");
    let made = std::process::Command::new("mkfifo").arg(dir.join("pipe")).status().unwrap();
    assert!(made.success());
    run_scheduled(
        &lua,
        r#"
        local pipe = dir .. "/pipe"
        defer(function()
            local w = fs.open(pipe, "w") fs.write(w, "through the pipe") fs.close(w)
        end)
        local r = fs.open(pipe, "r")
        read = fs.read(r)
        fs.close(r)
        "#,
    );
    let read: String = lua.load("return read").eval().unwrap();
    assert_eq!(read, "through the pipe");
    std::fs::remove_dir_all(dir).unwrap();
}

/// The refusals of the path functions, worded as Lute words them.
#[test]
fn path_functions_refuse_what_the_system_refuses() {
    let (lua, dir) = lua("refusals");
    let path = dir.to_string_lossy();
    assert_eq!(
        caught(&lua, r#"fs.remove(dir .. "/none")"#),
        format!("Error removing file {path}/none: no such file or directory")
    );
    assert_eq!(caught(&lua, "fs.remove()"), "main.luau:1: Error: no file supplied\n");
    assert_eq!(caught(&lua, "fs.mkdir()"), "main.luau:1: Error: expected 1 argument\n");
    assert_eq!(caught(&lua, "fs.mkdir('a', 'b')"), "main.luau:1: Error: expected 1 argument\n");
    assert_eq!(caught(&lua, "fs.rmdir()"), "main.luau:1: rmdir: no path supplied\n");
    assert_eq!(caught(&lua, "fs.rmdir('a', 'b')"), "main.luau:1: rmdir: too many arguments supplied\n");
    assert_eq!(
        caught(&lua, r#"fs.rmdir(dir .. "/none")"#),
        format!("Error removing directory {path}/none: no such file or directory")
    );
    assert_eq!(
        caught(&lua, "fs.stat(true)"),
        "main.luau:1: invalid argument #1 to 'stat' (string expected, got boolean)"
    );
    // a number is a path as `luaL_checkstring` has it
    let found: bool = lua.load("return fs.exists(12345678)").eval_now().unwrap();
    assert!(!found);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Looking at what is not there, or under a file, and the calls that take too many arguments.
#[test]
fn looking_at_missing_things_and_counting_arguments() {
    let (lua, dir) = lua("looking");
    std::fs::write(dir.join("f"), "x").unwrap();
    let path = dir.to_string_lossy();
    assert_eq!(
        caught(&lua, r#"fs.stat(dir .. "/none")"#),
        format!("Error getting metadata of file {path}/none: no such file or directory")
    );
    assert_eq!(
        caught(&lua, r#"fs.type(dir .. "/none")"#),
        format!("Error getting type of file {path}/none: no such file or directory")
    );
    assert_eq!(caught(&lua, "fs.exists('a', 'b')"), "main.luau:1: exists: too many arguments supplied\n");
    // A path under a file: Unix's `access` says `ENOTDIR`, which Lute raises. Windows' `GetFileAttributesW` says
    // `ERROR_PATH_NOT_FOUND` (libuv's `fs__access`, `src/win/fs.c:2465`), which libuv translates to `UV_ENOENT`
    // (`src/win/error.c:142`), as it does a name the system refuses (`ERROR_INVALID_NAME`, `:138`); Lute's
    // `exists` answers `false` for `UV_ENOENT` (`lute/fs/src/fs_impl.cpp:430`).
    #[cfg(unix)]
    assert_eq!(
        caught(&lua, r#"fs.exists(dir .. "/f/under")"#),
        format!("exists: Error checking existence of {path}/f/under: not a directory")
    );
    #[cfg(not(unix))]
    {
        let found: (bool, bool) = lua
            .load(r#"return fs.exists(dir .. "/f/under"), fs.exists(dir .. "/bad<name")"#)
            .eval_now()
            .unwrap();
        assert_eq!(found, (false, false));
    }
    for call in ["link", "symlink", "copy"] {
        assert_eq!(
            caught(&lua, &format!("fs.{call}('a', 'b', 'c')")),
            format!("main.luau:1: {call}: too many arguments supplied\n")
        );
    }
    assert_eq!(
        caught(&lua, r#"fs.symlink("x", dir .. "/f")"#),
        format!("symlink: Error creating symlink from x to {path}/f: file already exists")
    );
    assert_eq!(caught(&lua, "fs.listdir('a', 'b')"), "main.luau:1: listdir: too many arguments supplied\n");
    let e = caught(&lua, r#"for _ in fs.listdir(dir .. "/none") do end"#);
    assert!(e.starts_with("listdir: Error listing directory"), "{e}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// A write to a handle that can only read, a closed one, and the odd mode `+w` (both access bits).
#[test]
fn a_closed_or_read_only_handle_refuses_a_write() {
    let (lua, dir) = lua("handles");
    std::fs::write(dir.join("f"), "x").unwrap();
    // Unix's `write` and `read` say `EBADF` for a handle opened without the access; Windows says
    // `ERROR_ACCESS_DENIED`, which libuv's `fs__write` and `fs__read` take as `ERROR_INVALID_FLAGS`
    // (`src/win/fs.c:1090`, `:884`), `UV_EBADF` (`src/win/error.c:82`)
    let e = caught(&lua, r#"local h = fs.open(dir .. "/f") fs.write(h, "y")"#);
    assert_eq!(e, "Error writing file: bad file descriptor");
    let e = caught(&lua, r#"local h = fs.open(dir .. "/f", "w") fs.read(h)"#);
    assert_eq!(e, "Error reading file: bad file descriptor");
    let e = caught(&lua, r#"local h = fs.open(dir .. "/f", "w") fs.close(h) fs.write(h, "y")"#);
    assert_eq!(e, "main.luau:1: File handle is closed");
    let e = caught(&lua, r#"local h = fs.open(dir .. "/f", "w") fs.write(h, {})"#);
    assert_eq!(e, "main.luau:1: invalid argument #2 to 'write' (string expected, got table)");
    let e = caught(&lua, r#"local h = fs.open(dir .. "/f", "w") fs.write(h, 42) fs.close(h) fs.read(h)"#);
    assert_eq!(e, "main.luau:1: File handle is closed");
    assert_eq!(std::fs::read_to_string(dir.join("f")).unwrap(), "42");
    // what a system does with both access modes differs; either way the call returns or raises a string
    lua.load(r#"pcall(fs.open, dir .. "/g", "+w")"#).exec_now().unwrap();
    // reading a directory's handle fails as the system says
    #[cfg(unix)]
    {
        let e = caught(&lua, r"local h = fs.open(dir) fs.read(h)");
        assert_eq!(e, "Error reading file: illegal operation on a directory");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// Every kind of entry has Lute's name, and every error number its libuv wording.
#[cfg(unix)]
#[test]
fn entry_kinds_and_error_numbers_have_lutes_names() {
    use rustix::io::Errno;
    let (lua, dir) = lua("kinds");
    let kinds: String = lua
        .load(r#"return table.concat({ fs.type("/dev/null"), fs.type("/dev"), fs.type("/etc/hosts") }, ",")"#)
        .eval_now()
        .unwrap();
    assert_eq!(kinds, "char,dir,file");
    let fifo = dir.join("fifo");
    assert!(std::process::Command::new("mkfifo").arg(&fifo).status().unwrap().success());
    let socket = std::os::unix::net::UnixListener::bind(dir.join("sock")).unwrap();
    let more: String =
        lua.load(r#"return fs.type(dir .. "/fifo") .. "," .. fs.type(dir .. "/sock")"#).eval_now().unwrap();
    assert_eq!(more, "fifo,socket");
    drop(socket);
    for (errno, text) in [
        (Errno::ACCESS, "permission denied"),
        (Errno::PERM, "operation not permitted"),
        (Errno::NOENT, "no such file or directory"),
        (Errno::EXIST, "file already exists"),
        (Errno::NOTDIR, "not a directory"),
        (Errno::ISDIR, "illegal operation on a directory"),
        (Errno::NOTEMPTY, "directory not empty"),
        (Errno::XDEV, "cross-device link not permitted"),
        (Errno::INVAL, "invalid argument"),
        (Errno::BADF, "bad file descriptor"),
        (Errno::LOOP, "too many symbolic links encountered"),
        (Errno::NAMETOOLONG, "name too long"),
        (Errno::NOSPC, "no space left on device"),
        (Errno::ROFS, "read-only file system"),
        (Errno::MLINK, "too many links"),
        (Errno::BUSY, "resource busy or locked"),
        (Errno::MFILE, "too many open files"),
        (Errno::NFILE, "file table overflow"),
        (Errno::IO, "i/o error"),
        (Errno::FBIG, "file too large"),
        (Errno::NOMEM, "not enough memory"),
        (Errno::TXTBSY, "text file is busy"),
        (Errno::NXIO, "no such device or address"),
        (Errno::NODEV, "no such device"),
        (Errno::SPIPE, "invalid seek"),
        (Errno::FAULT, "bad address in system call argument"),
        (Errno::AGAIN, "resource temporarily unavailable"),
        (Errno::DOM, "unknown error"),
    ] {
        let error = std::io::Error::from_raw_os_error(errno.raw_os_error());
        assert_eq!(super::uv_strerror(&error), text);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// Closing a handle another thread is reading does not hold the VM while that read holds the file: the other
/// threads go on (here the one that has the test release the read; it once deadlocked). The test holds the
/// writing end of the pipe itself and closes it, which ends the read, only when the script calls `release()`:
/// nothing in the script races (its own writer once did, and the run failed under load). The close comes once the
/// read holds the file (`held`), and the read must end with what it read, not refused.
///
/// macOS can lose the end of a FIFO's input: a blocking `read` that races its only writer's close may never see
/// it, with no writer left (`.issues/macos/a-fifo-read-can-miss-its-only-writers-close.md`; a plain program with
/// no neoc in it loses it too). So when the run has not ended a second after the writer closed, the writer opens
/// the FIFO again and closes it, which ends the read; the test says on stderr each time it had to.
#[cfg(unix)]
#[test]
fn closing_a_handle_another_thread_reads_lets_the_others_run() {
    let (lua, dir) = scheduled("close-while-reading");
    let pipe = dir.join("pipe");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    let (release, released) = std::sync::mpsc::channel::<()>();
    let (ran, run_ended) = std::sync::mpsc::channel::<()>();
    // the writing end: opened once the script opens the reading end, closed when the script releases it
    let writer = std::thread::spawn(move || {
        let writing = std::fs::OpenOptions::new().write(true).open(&pipe).unwrap();
        let _ = released.recv_timeout(std::time::Duration::from_secs(20));
        drop(writing);
        for _ in 0..10 {
            if run_ended.recv_timeout(std::time::Duration::from_secs(1)).is_ok() {
                return;
            }
            eprintln!("the read missed the end of the pipe (macOS): the writer opens it again and closes it");
            // without waiting for a reader: the read may have ended meanwhile, and closed the reading end
            let flags =
                rustix::fs::OFlags::WRONLY | rustix::fs::OFlags::NONBLOCK | rustix::fs::OFlags::CLOEXEC;
            drop(rustix::fs::open(&pipe, flags, rustix::fs::Mode::empty()));
        }
    });
    let release = lua
        .create_function(move |_, ()| {
            release.send(()).ok();
            Ok(())
        })
        .unwrap();
    lua.globals().set("release", release).unwrap();
    // `held(r)`: waits, on the VM's thread, until the file of `r` is locked: by the read, the only thing that can
    // lock it before the script closes `r`, so the close comes while the read holds the file
    let held = lua
        .create_function(|_, handle: mlua::AnyUserData| {
            let file = handle.borrow::<super::Handle>()?.0.clone();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while file.file.try_lock().is_ok() {
                if std::time::Instant::now() > deadline {
                    return Err(mlua::Error::runtime("the read never locked the file"));
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            Ok(())
        })
        .unwrap();
    lua.globals().set("held", held).unwrap();
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        run_scheduled(
            &lua,
            r#"
            log = {}
            local r = fs.open(dir .. "/pipe", "r")
            defer(function()
                local ok, contents = pcall(fs.read, r)
                table.insert(log, "read " .. tostring(ok) .. " " .. tostring(contents))
            end)
            defer(function() held(r) fs.close(r) table.insert(log, "closed") end)
            defer(function() table.insert(log, "unrelated") release() end)
            "#,
        );
        let _ = ran.send(());
        let log: Vec<String> = lua.load("return log").eval().unwrap();
        let _ = done.send(log);
    });
    let log = finished.recv_timeout(std::time::Duration::from_secs(20)).expect("the run ended");
    writer.join().unwrap();
    assert_eq!(log.first().map(String::as_str), Some("unrelated"), "{log:?}");
    // the read that held the file ended at the end of the pipe, with what it read (nothing), not a refusal
    assert!(log.iter().any(|line| line == "read true "), "{log:?}");
    assert!(log.iter().any(|line| line == "closed"), "{log:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_module_is_registered_at_lute_fs() {
    assert!(neoc_vm_core::lute::module("fs").is_some());
}

/// Work that panics on the blocking pool is refused with what tokio says of it, not a panic of the VM.
#[test]
fn blocking_work_that_panics_is_refused() {
    let refused =
        runtime().block_on(super::blocking(|| -> super::LuteResult<()> { panic!("the work broke") }));
    assert!(matches!(refused, Err(super::LuteError::Plain(text)) if text.contains("panicked")));
}

/// An error with no system code (as Windows reports them, mapped by kind) is worded as libuv maps it.
#[test]
fn an_error_without_a_system_code_is_worded_by_its_kind() {
    use std::io::{Error, ErrorKind};
    for (kind, text) in [
        (ErrorKind::NotFound, "no such file or directory"),
        (ErrorKind::PermissionDenied, "permission denied"),
        (ErrorKind::AlreadyExists, "file already exists"),
        (ErrorKind::InvalidInput, "invalid argument"),
        (ErrorKind::DirectoryNotEmpty, "directory not empty"),
        (ErrorKind::NotADirectory, "not a directory"),
        (ErrorKind::ResourceBusy, "resource busy or locked"),
        (ErrorKind::Other, "unknown error"),
    ] {
        assert_eq!(super::uv_strerror(&Error::from(kind)), text, "{kind:?}");
    }
}

/// A read or write that finds the file closed once it gets it (the close came between the call's check and its
/// work) is refused as a closed handle is.
#[test]
fn a_read_or_write_that_finds_the_file_gone_is_refused_as_closed() {
    let (lua, dir) = lua("gone");
    let gone = super::Handle(std::sync::Arc::new(super::OpenFile {
        closed: std::sync::atomic::AtomicBool::new(false),
        file: std::sync::Mutex::new(None),
    }));
    lua.globals().set("gone", lua.create_userdata(gone).unwrap()).unwrap();
    assert_eq!(caught(&lua, "fs.read(gone)"), "File handle is closed");
    assert_eq!(caught(&lua, "fs.write(gone, 'x')"), "File handle is closed");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Each kind of entry has Lute's name, checked in Lute's order (`fileModeToType`): a folder, then a file, then a
/// character device, then a link, then the rest; one that is none of them is `unknown`. The kinds are synthetic, so
/// the ones no host has to show (a block device, a whiteout) are named here.
#[test]
fn entry_kinds_are_named_in_lutes_order() {
    /// The kinds an entry has, as bits.
    struct Made(u8);
    const DIR: u8 = 1;
    const FILE: u8 = 2;
    const SYMLINK: u8 = 4;
    const CHAR: u8 = 8;
    const BLOCK: u8 = 16;
    const FIFO: u8 = 32;
    const SOCKET: u8 = 64;
    impl super::Kind for Made {
        fn is_dir(&self) -> bool {
            self.0 & DIR != 0
        }
        fn is_file(&self) -> bool {
            self.0 & FILE != 0
        }
        fn is_symlink(&self) -> bool {
            self.0 & SYMLINK != 0
        }
        fn is_char(&self) -> bool {
            self.0 & CHAR != 0
        }
        fn is_block(&self) -> bool {
            self.0 & BLOCK != 0
        }
        fn is_fifo(&self) -> bool {
            self.0 & FIFO != 0
        }
        fn is_socket(&self) -> bool {
            self.0 & SOCKET != 0
        }
    }
    let name = |kinds: u8| super::type_name(&Made(kinds));
    assert_eq!(name(DIR | FILE), "dir");
    assert_eq!(name(FILE | CHAR), "file");
    assert_eq!(name(CHAR | SYMLINK), "char");
    assert_eq!(name(SYMLINK | BLOCK), "link");
    assert_eq!(name(BLOCK | FIFO), "block");
    assert_eq!(name(FIFO | SOCKET), "fifo");
    assert_eq!(name(SOCKET), "socket");
    assert_eq!(name(0), "unknown");
}

/// A time the system does not keep is zero, as libuv leaves it; one before the epoch is negative in both parts.
#[test]
fn times_the_system_does_not_keep_or_before_the_epoch() {
    assert_eq!(super::timespec(Err(std::io::Error::other("not kept"))), (0, 0));
    let before = std::time::SystemTime::UNIX_EPOCH - std::time::Duration::from_millis(1500);
    assert_eq!(super::timespec(Ok(before)), (-1, -500_000_000));
}

/// A copy that fails once the destination is open leaves no destination: here onto a FIFO whose reader stops
/// early, so the copy's writes fail once the pipe is full (on Linux, a FIFO cannot even be truncated).
#[cfg(unix)]
#[test]
fn a_copy_that_fails_once_the_destination_is_open_removes_it() {
    let (lua, dir) = lua("copy-fails");
    let path = dir.to_string_lossy().into_owned();
    // more than any pipe holds
    std::fs::write(dir.join("source"), vec![b'x'; 4 << 20]).unwrap();
    let fifo = dir.join("fifo");
    assert!(std::process::Command::new("mkfifo").arg(&fifo).status().unwrap().success());
    // a reader, so the copy's open of the FIFO for writing goes through, that reads one byte and goes
    let reading = fifo.clone();
    let reader = std::thread::spawn(move || {
        let mut byte = [0; 1];
        let _ = std::io::Read::read(&mut std::fs::File::open(reading).unwrap(), &mut byte);
    });
    let refused = caught(&lua, r#"fs.copy(dir .. "/source", dir .. "/fifo")"#);
    let refusal = if cfg!(target_os = "linux") { "invalid argument" } else { "broken pipe" };
    assert_eq!(refused, format!("copy: Error copying file from {path}/source to {path}/fifo: {refusal}"));
    reader.join().unwrap();
    assert!(!fifo.exists(), "the failed copy's destination was left");
    std::fs::remove_dir_all(dir).unwrap();
}

/// A destination that could not be truncated fails a copy, unless it is empty and the refusal is a permission
/// (ceph-fuse refuses a new read-only file), as libuv has it.
#[cfg(unix)]
#[test]
fn a_destination_that_cannot_be_truncated_fails_a_copy_unless_empty_and_refused() {
    use std::io::{Error, ErrorKind};
    assert!(!super::truncation_refused(&Error::from(ErrorKind::PermissionDenied), 0));
    assert!(super::truncation_refused(&Error::from(ErrorKind::PermissionDenied), 5));
    assert!(super::truncation_refused(&Error::from(ErrorKind::InvalidInput), 0));
}

/// An access alone is not an event; watching with no callback, or what cannot be watched, is refused in Lute's
/// words; a watch error is worded as libuv words it.
#[test]
fn watching_what_cannot_be_watched_is_refused_in_lutes_words() {
    assert_eq!(super::events(notify::EventKind::Access(notify::event::AccessKind::Any)), None);
    let (lua, dir) = scheduled_engine("watch-refused");
    assert_eq!(
        caught(&lua, "fs.watch(dir, 'x')"),
        "main.luau:1: invalid argument #2 to 'watch' (function expected, got string)"
    );
    assert_eq!(
        caught(&lua, "fs.watch(dir, 1)"),
        "main.luau:1: invalid argument #2 to 'watch' (function expected, got number)"
    );
    assert_eq!(
        caught(&lua, "fs.watch(dir, 1.5)"),
        "main.luau:1: invalid argument #2 to 'watch' (function expected, got number)"
    );
    assert_eq!(
        caught(&lua, r#"fs.watch(dir .. "/none", function() end)"#),
        "main.luau:1: no such file or directory"
    );
    let io = notify::Error::io(std::io::Error::from_raw_os_error(2));
    assert_eq!(super::watch_error(&io), super::uv_strerror(&std::io::Error::from_raw_os_error(2)));
    assert_eq!(super::watch_error(&notify::Error::path_not_found()), "no such file or directory");
    assert_eq!(
        super::watch_error(&notify::Error::new(notify::ErrorKind::MaxFilesWatch)),
        "no space left on device"
    );
    assert_eq!(super::watch_error(&notify::Error::generic("anything else")), "unknown error");
    std::fs::remove_dir_all(dir).unwrap();
}

/// [`scheduled`]'s engine, for calls that need a scheduler outside a run (`watch` holds a handle).
fn scheduled_engine(name: &str) -> (mlua::Lua, std::path::PathBuf) {
    scheduled(name)
}

/// A handle is a userdata to `typeof`, as Lute's light userdata is.
#[test]
fn a_handle_is_a_userdata_to_typeof() {
    let (lua, dir) = lua("typeof");
    let kind: String = lua
        .load("local handle = fs.open(dir .. '/f', 'w') local kind = typeof(handle) fs.close(handle) return kind")
        .eval_now()
        .unwrap();
    assert_eq!(kind, "userdata");
    std::fs::remove_dir_all(dir).unwrap();
}

/// A path or a mode ends at its first NUL byte, as it does in the C strings Lute reads them into (the message names
/// the shortened path); what is written does not.
#[test]
fn a_path_or_mode_ends_at_its_first_nul_byte_and_written_bytes_do_not() {
    let (lua, dir) = lua("nul");
    lua.load(
        r#"
        local handle = fs.open(dir .. "/a\0b", "w\0x")
        fs.write(handle, "x\0y")
        fs.close(handle)
        fs.mkdir(dir .. "/d\0e")
        "#,
    )
    .exec_now()
    .unwrap();
    assert_eq!(std::fs::read(dir.join("a")).unwrap(), b"x\0y");
    assert!(dir.join("d").is_dir());
    assert_eq!(
        caught(&lua, r#"fs.open(dir .. "/none\0x")"#),
        format!("Error opening file {}/none: no such file or directory", dir.display())
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// A destination its open accepted for writing but `ftruncate` refuses for a reason other than a permission fails the
/// copy at once, as libuv's does (here a handle opened to read, which `ftruncate` refuses as invalid).
#[cfg(unix)]
#[test]
fn a_destination_that_refuses_truncation_fails_the_fill() {
    let dir = std::env::temp_dir().join(format!("neoc-lute-fs-{}-fill", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("source"), "from").unwrap();
    std::fs::write(dir.join("dest"), "to").unwrap();
    let mut source = std::fs::File::open(dir.join("source")).unwrap();
    let metadata = source.metadata().unwrap();
    let mut dest = std::fs::File::open(dir.join("dest")).unwrap();
    let error = super::fill(&mut source, &metadata, &mut dest).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(std::fs::read(dir.join("dest")).unwrap(), b"to");
    std::fs::remove_dir_all(dir).unwrap();
}

/// A folder whose reading fails after it was opened is refused as a listing, in libuv's `scandir` words, not as an
/// entry; the entries read before the failure are not given.
#[test]
fn a_folder_that_fails_to_read_is_a_listing_error() {
    // `operation not permitted` on each system: EPERM on Unix, ERROR_ACCESS_DENIED (5) on Windows
    let denied = if cfg!(windows) { 5 } else { 1 };
    let entries = vec![Ok(1), Err(std::io::Error::from_raw_os_error(denied)), Ok(3)];
    let error =
        super::collect_entries(b"d", entries.into_iter(), |n: usize| (vec![b'x'; n], "file")).unwrap_err();
    assert!(
        matches!(error, super::LuteError::Plain(text) if text == "listdir: Error listing directory d (operation not permitted)")
    );
    let ok = vec![Ok(2), Ok(1)];
    assert_eq!(
        super::collect_entries(b"d", ok.into_iter(), |n: usize| (vec![b'x'; n], "file")).unwrap(),
        vec![(b"xx".to_vec(), "file"), (b"x".to_vec(), "file")]
    );
}
