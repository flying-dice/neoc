//! `@lute/fs`, as Lute's `lute/fs/src/fs.cpp` and `fs_impl.cpp` build it (`luteopen_fs`): a read-only table of
//! functions over files and folders.
//!
//! Each function behaves as Lute's C++ does where that differs from its `.luau` definitions: a handle is opened with
//! the flags Lute derives from the mode string (so `"x"` is a read-only handle on a new file and `"a"` does not
//! create), errors are raised as Lute raises them, as plain strings ([`neoc_vm_core::lute::function`]): what libuv
//! refuses is the message alone (`Error opening file <path>: <libuv's text>`), and a bad argument is `luaL_error`'s,
//! after the calling line. A listing is sorted as libuv's `scandir` sorts it, and `copy` is libuv's `uv_fs_copyfile`
//! (a file copied onto itself is left as it is). `stat` gives a file's times as `@lute/time` durations since the
//! epoch. `watch` calls its callback on a thread of its own through the scheduler, as Lute's `scheduleLuauCallback`
//! does, and keeps a run alive until it is closed, as libuv's handle keeps Lute's loop alive.
//!
//! As in Lute, every function but `watch` yields while the system works ([`async_function`]): the work runs on tokio's
//! blocking pool and the scheduler's other threads run meanwhile (a script that opens a FIFO for reading while a task
//! writes it goes on). Arguments are checked before the call yields, so their errors name the calling line.

#![allow(clippy::needless_pass_by_value)] // mlua hands a function its arguments by value

use std::ffi::OsStr;
use std::fs::File;
use std::future::Future;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use neoc_vm_core::lute::{LuteError, LuteResult, async_function, function};
use neoc_vm_core::mlua::{self, AnyUserData, Lua, MultiValue, Table, UserData, UserDataMethods, Value};
use neoc_vm_core::scheduler;
use notify::Watcher as _;

#[cfg(any(not(unix), test))]
mod windows;

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "fs", open }
}

/// An open file. Lute hands scripts a light userdata holding a descriptor; closing it leaves the handle refusing use.
/// The file is shared with the blocking work that reads or writes it.
struct Handle(Arc<OpenFile>);

/// A handle's file, and whether the script has closed it. The flag is read and set on the VM's thread without the
/// file's lock, which the blocking work holds while it reads or writes: a `close` while another thread reads a pipe
/// waits for that read off the VM's thread, and the other threads run meanwhile.
struct OpenFile {
    closed: AtomicBool,
    file: Mutex<Option<File>>,
}

impl OpenFile {
    fn new(file: File) -> Self {
        Self { closed: AtomicBool::new(false), file: Mutex::new(Some(file)) }
    }

    /// The file, locked (by the blocking work, off the VM's thread).
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<File>> {
        self.file.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl UserData for Handle {}

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let fs = lua.create_table()?;
    fs.raw_set("open", async_function(lua, open_file)?)?;
    fs.raw_set("read", async_function(lua, read)?)?;
    fs.raw_set("write", async_function(lua, write)?)?;
    fs.raw_set("close", async_function(lua, close)?)?;
    fs.raw_set("remove", async_function(lua, remove)?)?;
    fs.raw_set("stat", async_function(lua, stat)?)?;
    fs.raw_set("exists", async_function(lua, exists)?)?;
    fs.raw_set("type", async_function(lua, type_of)?)?;
    fs.raw_set("link", async_function(lua, link)?)?;
    fs.raw_set("symlink", async_function(lua, symlink)?)?;
    fs.raw_set("copy", async_function(lua, copy)?)?;
    fs.raw_set("mkdir", async_function(lua, mkdir)?)?;
    fs.raw_set("listdir", async_function(lua, listdir)?)?;
    fs.raw_set("rmdir", async_function(lua, rmdir)?)?;
    fs.raw_set("watch", function(lua, watch)?)?;
    fs.set_readonly(true);
    Ok(fs)
}

// ---- arguments, as Lute's `luaL_check*` and argument counts read them ----

/// Raises `message` as `luaL_errorL` raises it from a C function: after the calling line.
fn fail<T>(message: impl Into<String>) -> LuteResult<T> {
    Err(LuteError::Located(message.into()))
}

/// Raises what libuv refused as Lute's `UVRequest::fail` raises it: the message alone.
fn refused<T>(message: impl Into<String>) -> LuteResult<T> {
    Err(LuteError::Plain(message.into()))
}

/// The work of a call, run on tokio's blocking pool while the calling thread waits in the scheduler, as Lute's
/// thread waits while libuv works.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> LuteResult<T> + Send + 'static) -> LuteResult<T> {
    match tokio::task::spawn_blocking(work).await {
        Ok(done) => done,
        Err(error) => refused(error.to_string()),
    }
}

/// `luaL_checkstring(L, index)` (1-based): a string, or a number converted to one; the string's bytes. Otherwise
/// `luaL_typeerror`'s message: `invalid argument` for a value of another type, `missing argument` for none.
fn check_string(lua: &Lua, args: &MultiValue, index: usize, function: &str) -> LuteResult<Vec<u8>> {
    let value = args.get(index - 1).cloned();
    let got = match value {
        Some(Value::String(text)) => return Ok(text.as_bytes().to_vec()),
        // a number always makes a string
        Some(number @ (Value::Integer(_) | Value::Number(_))) => {
            return Ok(lua.coerce_string(number)?.map_or_else(Vec::new, |text| text.as_bytes().to_vec()));
        }
        Some(other) => other.type_name(),
        None => return fail(format!("missing argument #{index} to '{function}' (string expected)")),
    };
    fail(format!("invalid argument #{index} to '{function}' (string expected, got {got})"))
}

/// A path argument as the system's path.
fn path_of(bytes: &[u8]) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        PathBuf::from(OsStr::from_bytes(bytes))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(OsStr::new(&*String::from_utf8_lossy(bytes)))
    }
}

/// A path as `%s` prints it in Lute's messages.
fn shown(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// libuv's text for an I/O error (`uv_strerror` of the code libuv makes of the system's).
fn uv_strerror(error: &io::Error) -> String {
    error.raw_os_error().map_or_else(|| kind_text(error.kind()), system_text).to_owned()
}

/// `uv_strerror`'s text for libuv's "no such file or directory" (`UV_ENOENT`).
const NO_ENTRY: &str = "no such file or directory";

/// libuv's text for a system code. On Unix libuv's code is the errno itself, negated.
#[cfg(unix)]
fn system_text(code: i32) -> &'static str {
    use rustix::io::Errno;
    match Errno::from_raw_os_error(code) {
        Errno::ACCESS => "permission denied",
        Errno::PERM => "operation not permitted",
        Errno::NOENT => NO_ENTRY,
        Errno::EXIST => "file already exists",
        Errno::NOTDIR => "not a directory",
        Errno::ISDIR => "illegal operation on a directory",
        Errno::NOTEMPTY => "directory not empty",
        Errno::XDEV => "cross-device link not permitted",
        Errno::INVAL => "invalid argument",
        Errno::BADF => "bad file descriptor",
        Errno::LOOP => "too many symbolic links encountered",
        Errno::NAMETOOLONG => "name too long",
        Errno::NOSPC => "no space left on device",
        Errno::ROFS => "read-only file system",
        Errno::MLINK => "too many links",
        Errno::BUSY => "resource busy or locked",
        Errno::MFILE => "too many open files",
        Errno::NFILE => "file table overflow",
        Errno::IO => "i/o error",
        Errno::FBIG => "file too large",
        Errno::NOMEM => "not enough memory",
        Errno::TXTBSY => "text file is busy",
        Errno::NXIO => "no such device or address",
        Errno::NODEV => "no such device",
        Errno::SPIPE => "invalid seek",
        Errno::FAULT => "bad address in system call argument",
        Errno::AGAIN => "resource temporarily unavailable",
        Errno::PIPE => "broken pipe",
        _ => "unknown error",
    }
}

/// On Windows libuv translates the system's code first (`uv_translate_sys_error`).
#[cfg(not(unix))]
fn system_text(code: i32) -> &'static str {
    windows::text(code)
}

/// An error with no system code, by its kind, worded as libuv words the code the kind stands for.
fn kind_text(kind: io::ErrorKind) -> &'static str {
    match kind {
        io::ErrorKind::NotFound => NO_ENTRY,
        io::ErrorKind::PermissionDenied => "permission denied",
        io::ErrorKind::AlreadyExists => "file already exists",
        io::ErrorKind::InvalidInput => "invalid argument",
        io::ErrorKind::DirectoryNotEmpty => "directory not empty",
        io::ErrorKind::NotADirectory => "not a directory",
        io::ErrorKind::ResourceBusy => "resource busy or locked",
        _ => "unknown error",
    }
}

/// Which way a handle's bytes were going when the system refused them.
#[derive(Clone, Copy)]
enum Transfer {
    Read,
    Write,
}

/// libuv's text for a failed read or write of a handle. Unix's `read` and `write` refuse a handle opened without the
/// access with `EBADF` themselves; libuv's Windows `fs__read` and `fs__write` make the same of the system's refusal.
fn transfer_strerror(error: &io::Error, transfer: Transfer) -> String {
    error
        .raw_os_error()
        .map_or_else(|| kind_text(error.kind()), |code| transfer_text(code, transfer))
        .to_owned()
}

#[cfg(unix)]
fn transfer_text(code: i32, _: Transfer) -> &'static str {
    system_text(code)
}

#[cfg(not(unix))]
fn transfer_text(code: i32, transfer: Transfer) -> &'static str {
    windows::transfer_text(code, transfer)
}

// ---- handles ----

/// `getFileHandle`: the handle at argument 1, or Lute's refusal.
fn handle_of(args: &MultiValue) -> LuteResult<AnyUserData> {
    match args.front() {
        Some(Value::UserData(data)) if data.is::<Handle>() => Ok(data.clone()),
        _ => fail("Error: expected file handle"),
    }
}

/// The flags Lute's `setFlags` derives from a mode string, and the creation mode it picks.
#[derive(Default)]
struct Flags {
    /// The `O_*` bits set so far ([`WRITE_ONLY`] and the rest).
    bits: u8,
    mode: u32,
}

/// `O_WRONLY`.
const WRITE_ONLY: u8 = 1;
/// `O_RDWR`, set by `+`.
const READ_WRITE: u8 = 2;
/// `O_TRUNC`.
const TRUNCATE: u8 = 4;
/// `O_CREAT`.
const CREATE: u8 = 8;
/// `O_EXCL`.
const EXCLUSIVE: u8 = 16;
/// `O_APPEND`.
const APPEND: u8 = 32;

impl Flags {
    /// `setFlags`: each character in turn, as the C switch reads it. `None` when a character is not a mode.
    fn parse(mode: &[u8]) -> Option<Self> {
        let mut flags = Self::default();
        for &c in mode {
            match c {
                b'r' => {}
                b'w' => {
                    flags.bits |= WRITE_ONLY | TRUNCATE | CREATE;
                    flags.mode = 0o666;
                }
                b'x' => {
                    flags.bits |= CREATE | EXCLUSIVE;
                    flags.mode = 0o700;
                }
                b'a' => flags.bits |= WRITE_ONLY | APPEND,
                b'+' => {
                    flags.bits = (flags.bits & !WRITE_ONLY) | READ_WRITE;
                    if flags.has(TRUNCATE) {
                        flags.bits |= CREATE;
                        flags.mode = 0o777;
                    }
                }
                _ => return None,
            }
        }
        Some(flags)
    }

    fn has(&self, bit: u8) -> bool {
        self.bits & bit != 0
    }
}

/// `open(path, flags, mode)` as `open(2)` takes them.
#[cfg(unix)]
fn open_with(path: &Path, flags: &Flags) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags};
    let mut bits = OFlags::CLOEXEC;
    match (flags.has(READ_WRITE), flags.has(WRITE_ONLY)) {
        (true, true) => bits |= OFlags::RDWR | OFlags::WRONLY,
        (true, false) => bits |= OFlags::RDWR,
        (false, true) => bits |= OFlags::WRONLY,
        (false, false) => {}
    }
    bits.set(OFlags::TRUNC, flags.has(TRUNCATE));
    bits.set(OFlags::CREATE, flags.has(CREATE));
    bits.set(OFlags::EXCL, flags.has(EXCLUSIVE));
    bits.set(OFlags::APPEND, flags.has(APPEND));
    #[allow(clippy::useless_conversion)]
    let mode = Mode::from_bits_truncate(flags.mode.try_into().unwrap_or(0));
    Ok(File::from(rustix::fs::open(path, bits, mode)?))
}

/// The same on Windows, as libuv's `fs__open` turns the flags into `CreateFileW`'s: the access (`FILE_GENERIC_READ`
/// for a handle that does not write) and the disposition (`O_CREAT | O_EXCL` is `CREATE_NEW`, whatever the access).
#[cfg(not(unix))]
fn open_with(path: &Path, flags: &Flags) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt as _;
    /// `FILE_GENERIC_READ`, the access libuv asks for a handle that only reads.
    const FILE_GENERIC_READ: u32 = 0x0012_0089;
    let write = flags.has(WRITE_ONLY) || flags.has(READ_WRITE);
    let exclusive = flags.has(CREATE) && flags.has(EXCLUSIVE);
    let mut options = std::fs::OpenOptions::new();
    options
        .read(flags.has(READ_WRITE) || !flags.has(WRITE_ONLY))
        .write(write && !flags.has(APPEND))
        .append(flags.has(APPEND))
        .truncate(flags.has(TRUNCATE))
        .create(flags.has(CREATE) && !exclusive)
        .create_new(exclusive);
    if exclusive && !write {
        // std creates a file only for a handle that writes: ask for one, then give it libuv's read-only access.
        options.write(true).access_mode(FILE_GENERIC_READ);
    }
    options.open(path)
}

/// `open(path, mode?)`: opens `path`, `mode` defaulting to `"r"`.
fn open_file(
    lua: &Lua,
    args: MultiValue,
) -> LuteResult<impl Future<Output = LuteResult<AnyUserData>> + use<>> {
    if args.is_empty() {
        return fail("Error: no file supplied\n");
    }
    let path = check_string(lua, &args, 1, "open")?;
    let mode = match args.get(1) {
        None | Some(Value::Nil) => b"r".to_vec(),
        Some(_) => check_string(lua, &args, 2, "open")?,
    };
    let Some(flags) = Flags::parse(&mode) else {
        return fail(format!("Error decoding mode: {}\n", shown(&mode)));
    };
    let lua = lua.clone();
    Ok(async move {
        let file = blocking(move || {
            open_with(&path_of(&path), &flags).or_else(|error| {
                refused(format!("Error opening file {}: {}", shown(&path), uv_strerror(&error)))
            })
        })
        .await?;
        Ok(lua.create_userdata(Handle(Arc::new(OpenFile::new(file))))?)
    })
}

/// The file of the handle at argument 1, refused as Lute refuses a closed one (`message`) before the call yields. The
/// file's lock is not taken here, on the VM's thread: another thread's read may hold it.
fn open_handle(args: &MultiValue, message: &str) -> LuteResult<Arc<OpenFile>> {
    let data = handle_of(args)?;
    let file = data.borrow::<Handle>()?.0.clone();
    if file.closed.load(Ordering::SeqCst) {
        return fail(message);
    }
    Ok(file)
}

/// `read(handle)`: the rest of the file from the handle's position, to its end.
fn read(
    lua: &Lua,
    args: MultiValue,
) -> LuteResult<impl Future<Output = LuteResult<mlua::LuaString>> + use<>> {
    let file = open_handle(&args, "File handle is closed")?;
    let lua = lua.clone();
    Ok(async move {
        let bytes = blocking(move || {
            let mut guard = file.lock();
            let Some(file) = guard.as_mut() else {
                return refused("File handle is closed");
            };
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).map(|_| bytes).or_else(|error| {
                refused(format!("Error reading file: {}", transfer_strerror(&error, Transfer::Read)))
            })
        })
        .await?;
        Ok(lua.create_string(bytes)?)
    })
}

/// `write(handle, contents)`: writes all of `contents` at the handle's position (the end, for an appending one).
fn write(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<()>> + use<>> {
    let data = handle_of(&args)?;
    let contents = check_string(lua, &args, 2, "write")?;
    drop(data);
    let file = open_handle(&args, "File handle is closed")?;
    Ok(blocking(move || {
        let mut guard = file.lock();
        let Some(file) = guard.as_mut() else {
            return refused("File handle is closed");
        };
        file.write_all(&contents).or_else(|error| {
            refused(format!("Error writing file: {}", transfer_strerror(&error, Transfer::Write)))
        })
    }))
}

/// `close(handle)`: closes the handle; closing it again is an error. The handle refuses use from the call on; the file
/// itself is closed off the VM's thread, once a read or write another thread has under way lets it go.
fn close(_lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<()>> + use<>> {
    let data = handle_of(&args)?;
    let file = data.borrow::<Handle>()?.0.clone();
    if file.closed.swap(true, Ordering::SeqCst) {
        return fail("File handle is already closed");
    }
    Ok(blocking(move || {
        drop(file.lock().take());
        Ok(())
    }))
}

// ---- paths ----

/// `remove(path)`: unlinks a file (a folder is refused, as `unlink` refuses it).
fn remove(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<()>> + use<>> {
    if args.is_empty() {
        return fail("Error: no file supplied\n");
    }
    if args.len() > 1 {
        return fail("Error: too many arguments supplied\n");
    }
    let path = check_string(lua, &args, 1, "remove")?;
    Ok(blocking(move || {
        std::fs::remove_file(path_of(&path)).or_else(|error| {
            refused(format!("Error removing file {}: {}", shown(&path), uv_strerror(&error)))
        })
    }))
}

/// `mkdir(path)`: creates one folder, mode 0777 under the umask.
fn mkdir(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<()>> + use<>> {
    if args.len() != 1 {
        return fail("Error: expected 1 argument\n");
    }
    let path = check_string(lua, &args, 1, "mkdir")?;
    Ok(blocking(move || {
        std::fs::create_dir(path_of(&path)).or_else(|error| {
            refused(format!("Error creating directory {}: {}", shown(&path), uv_strerror(&error)))
        })
    }))
}

/// `rmdir(path)`: removes an empty folder.
fn rmdir(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<()>> + use<>> {
    if args.is_empty() {
        return fail("rmdir: no path supplied\n");
    }
    if args.len() > 1 {
        return fail("rmdir: too many arguments supplied\n");
    }
    let path = check_string(lua, &args, 1, "rmdir")?;
    Ok(blocking(move || {
        std::fs::remove_dir(path_of(&path)).or_else(|error| {
            refused(format!("Error removing directory {}: {}", shown(&path), uv_strerror(&error)))
        })
    }))
}

/// Lute's name for what `mode` says an entry is (`fileModeToType`): checked in its order, symbolic links only for
/// an entry that was not followed.
fn type_name(kind: std::fs::FileType) -> &'static str {
    if kind.is_dir() {
        "dir"
    } else if kind.is_file() {
        "file"
    } else if cfg!(unix) && is_char(kind) {
        "char"
    } else if kind.is_symlink() {
        "link"
    } else if cfg!(unix) && is_block(kind) {
        "block"
    } else if cfg!(unix) && is_fifo(kind) {
        "fifo"
    } else if cfg!(unix) && is_socket(kind) {
        "socket"
    } else {
        // excluded from coverage: on Unix only a BSD union mount's whiteout entry gets here, which no test can make;
        // elsewhere (Windows) an entry that is no folder, file or link
        "unknown"
    }
}

#[cfg(unix)]
fn is_char(kind: std::fs::FileType) -> bool {
    std::os::unix::fs::FileTypeExt::is_char_device(&kind)
}
#[cfg(unix)]
fn is_block(kind: std::fs::FileType) -> bool {
    std::os::unix::fs::FileTypeExt::is_block_device(&kind)
}
#[cfg(unix)]
fn is_fifo(kind: std::fs::FileType) -> bool {
    std::os::unix::fs::FileTypeExt::is_fifo(&kind)
}
#[cfg(unix)]
fn is_socket(kind: std::fs::FileType) -> bool {
    std::os::unix::fs::FileTypeExt::is_socket(&kind)
}
#[cfg(not(unix))]
fn is_char(_: std::fs::FileType) -> bool {
    false
}
#[cfg(not(unix))]
fn is_block(_: std::fs::FileType) -> bool {
    false
}
#[cfg(not(unix))]
fn is_fifo(_: std::fs::FileType) -> bool {
    false
}
#[cfg(not(unix))]
fn is_socket(_: std::fs::FileType) -> bool {
    false
}

/// Whether no one may write to the entry: `!(mode & 0222)`.
fn is_readonly(metadata: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        metadata.permissions().mode() & 0o222 == 0
    }
    #[cfg(not(unix))]
    {
        metadata.permissions().readonly()
    }
}

/// A time of a file as libuv's `uv_timespec_t` holds it: seconds and nanoseconds since the epoch (zero when the system
/// does not keep it, as libuv leaves a birth time it cannot read).
fn timespec(time: io::Result<SystemTime>) -> (i64, i32) {
    let Ok(time) = time else {
        return (0, 0);
    };
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(since) => (
            i64::try_from(since.as_secs()).unwrap_or(i64::MAX),
            i32::try_from(since.subsec_nanos()).unwrap_or(0),
        ),
        Err(before) => {
            let before = before.duration();
            (
                -i64::try_from(before.as_secs()).unwrap_or(i64::MAX),
                -i32::try_from(before.subsec_nanos()).unwrap_or(0),
            )
        }
    }
}

/// What `stat` reads of a file before it makes the table.
struct Stat {
    kind: &'static str,
    size: u64,
    readonly: bool,
    created: (i64, i32),
    accessed: (i64, i32),
    modified: (i64, i32),
}

/// `stat(path)`: `{ type, size, created, accessed, modified, permissions = { readonly } }` of what `path` leads to
/// (links are followed); the times are `@lute/time` durations since the epoch, as Lute's
/// `createDurationFromTimespec` makes them.
fn stat(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<Table>> + use<>> {
    let path = check_string(lua, &args, 1, "stat")?;
    let lua = lua.clone();
    Ok(async move {
        let stat = blocking(move || {
            let metadata = std::fs::metadata(path_of(&path)).or_else(|error| {
                refused(format!("Error getting metadata of file {}: {}", shown(&path), uv_strerror(&error)))
            })?;
            Ok(Stat {
                kind: type_name(metadata.file_type()),
                size: metadata.len(),
                readonly: is_readonly(&metadata),
                created: timespec(metadata.created()),
                accessed: timespec(metadata.accessed()),
                modified: timespec(metadata.modified()),
            })
        })
        .await?;
        let table = lua.create_table_with_capacity(0, 6)?;
        table.raw_set("type", stat.kind)?;
        // Lute converts the size to a double, "fine unless the file is 9 petabytes".
        #[allow(clippy::cast_precision_loss)]
        table.raw_set("size", stat.size as f64)?;
        for (name, (sec, nsec)) in
            [("created", stat.created), ("accessed", stat.accessed), ("modified", stat.modified)]
        {
            table.raw_set(name, neoc_vm_lute_time::duration_from_timespec(&lua, sec, nsec)?)?;
        }
        let permissions = lua.create_table_with_capacity(0, 1)?;
        permissions.raw_set("readonly", stat.readonly)?;
        table.raw_set("permissions", permissions)?;
        Ok(table)
    })
}

/// `exists(path)`: whether `path` leads to something (`access(F_OK)`); only what libuv calls no such entry
/// (`UV_ENOENT`, which on Windows is also a path under a file and a name the system refuses) is a plain `false`.
fn exists(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<bool>> + use<>> {
    if args.len() > 1 {
        return fail("exists: too many arguments supplied\n");
    }
    let path = check_string(lua, &args, 1, "exists")?;
    Ok(blocking(move || match std::fs::metadata(path_of(&path)) {
        Ok(_) => Ok(true),
        Err(error) => match uv_strerror(&error) {
            text if text == NO_ENTRY => Ok(false),
            text => refused(format!("exists: Error checking existence of {}: {text}", shown(&path))),
        },
    }))
}

/// `type(path)`: what `path` leads to: `file`, `dir`, `char`, `block`, `fifo`, `socket` or `unknown`.
fn type_of(
    lua: &Lua,
    args: MultiValue,
) -> LuteResult<impl Future<Output = LuteResult<&'static str>> + use<>> {
    let path = check_string(lua, &args, 1, "type")?;
    Ok(blocking(move || {
        let metadata = std::fs::metadata(path_of(&path)).or_else(|error| {
            refused(format!("Error getting type of file {}: {}", shown(&path), uv_strerror(&error)))
        })?;
        Ok(type_name(metadata.file_type()))
    }))
}

/// The two paths of `link`, `symlink` and `copy`, after Lute's argument-count check.
fn pair(lua: &Lua, args: &MultiValue, function: &str) -> LuteResult<(Vec<u8>, Vec<u8>)> {
    if args.len() > 2 {
        return fail(format!("{function}: too many arguments supplied\n"));
    }
    Ok((check_string(lua, args, 1, function)?, check_string(lua, args, 2, function)?))
}

/// `link(path, dest)`: a hard link at `dest` to `path`.
fn link(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<()>> + use<>> {
    let (path, dest) = pair(lua, &args, "link")?;
    Ok(blocking(move || {
        std::fs::hard_link(path_of(&path), path_of(&dest)).or_else(|error| {
            refused(format!(
                "link: Error creating link from {} to {}: {}",
                shown(&path),
                shown(&dest),
                uv_strerror(&error)
            ))
        })
    }))
}

/// `symlink(path, dest)`: a symbolic link at `dest` that says `path`.
fn symlink(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<()>> + use<>> {
    let (path, dest) = pair(lua, &args, "symlink")?;
    Ok(blocking(move || {
        make_symlink(&path_of(&path), &path_of(&dest)).or_else(|error| {
            refused(format!(
                "symlink: Error creating symlink from {} to {}: {}",
                shown(&path),
                shown(&dest),
                uv_strerror(&error)
            ))
        })
    }))
}

#[cfg(unix)]
fn make_symlink(target: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// On Windows Lute asks for a directory link when the target is a folder.
#[cfg(not(unix))]
fn make_symlink(target: &Path, link: &Path) -> io::Result<()> {
    if target.is_dir() {
        std::os::windows::fs::symlink_dir(target, link)
    } else {
        std::os::windows::fs::symlink_file(target, link)
    }
}

/// `copy(path, dest)`: copies a file, replacing `dest` (`uv_fs_copyfile` with no flags).
fn copy(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<()>> + use<>> {
    let (path, dest) = pair(lua, &args, "copy")?;
    Ok(blocking(move || {
        copy_file(&path_of(&path), &path_of(&dest)).or_else(|error| {
            refused(format!(
                "copy: Error copying file from {} to {}: {}",
                shown(&path),
                shown(&dest),
                uv_strerror(&error)
            ))
        })
    }))
}

/// libuv 1.50's `uv__fs_copyfile` on Unix. The source is opened to read, and the destination to write, created with
/// the source's mode when it is not there and not truncated yet. When the two are one file (the same path twice, or
/// two hard links) nothing more is done and the copy succeeds; otherwise the destination is truncated, given the
/// source's times, owner (where allowed) and mode, then the source's bytes. When a step fails the destination is
/// removed.
#[cfg(unix)]
fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
    let mut source = File::open(from)?;
    let metadata = source.metadata()?;
    let mut dest =
        std::fs::OpenOptions::new().write(true).create(true).mode(metadata.mode() & 0o7777).open(to)?;
    let copied = fill(&mut source, &metadata, &mut dest);
    drop(dest);
    if copied.is_err() {
        let _ = std::fs::remove_file(to);
    }
    copied
}

/// What `uv__fs_copyfile` does once both files are open.
#[cfg(unix)]
fn fill(source: &mut File, metadata: &std::fs::Metadata, dest: &mut File) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let existing = dest.metadata()?;
    if (metadata.dev(), metadata.ino()) == (existing.dev(), existing.ino()) {
        return Ok(());
    }
    if let Some(error) = dest.set_len(0).err().filter(|error| truncation_refused(error, existing.len())) {
        // excluded from coverage on macOS: a test reaches it only on Linux (a FIFO cannot be truncated there);
        // macOS truncates anything this open can open for writing
        return Err(error);
    }
    let times =
        std::fs::FileTimes::new().set_accessed(metadata.accessed()?).set_modified(metadata.modified()?);
    dest.set_times(times)?;
    // `cp -p` does not care whether the owner can be given, and neither does libuv.
    let _ = std::os::unix::fs::fchown(&*dest, Some(metadata.uid()), Some(metadata.gid()));
    dest.set_permissions(std::fs::Permissions::from_mode(metadata.mode() & 0o7777))?;
    io::copy(source, dest).map(drop)
}

/// Whether a destination that could not be truncated fails the copy: libuv lets pass an empty file it could not
/// truncate (ceph-fuse refuses a new read-only file).
#[cfg(unix)]
fn truncation_refused(error: &io::Error, existing: u64) -> bool {
    error.kind() != io::ErrorKind::PermissionDenied || existing > 0
}

/// libuv 1.50's `fs__copyfile` on Windows: `CopyFileW`, and when that refuses because the file is busy, success if the
/// two paths are one file.
#[cfg(not(unix))]
fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    /// The system's codes libuv reads as `UV_EBUSY`: `ERROR_SHARING_VIOLATION`, `ERROR_LOCK_VIOLATION` and
    /// `ERROR_PIPE_BUSY`.
    const BUSY: [i32; 3] = [32, 33, 231];
    match std::fs::copy(from, to) {
        Ok(_) => Ok(()),
        Err(error)
            if error.raw_os_error().is_some_and(|code| BUSY.contains(&code))
                && same_file::is_same_file(from, to).unwrap_or(false) =>
        {
            Ok(())
        }
        Err(error) => Err(error),
    }
}

/// `listdir(path)`: `{ { name, type } }` for the entries of a folder, sorted by name as `scandir`'s `alphasort` sorts
/// in the C locale, a link reported as `link`.
fn listdir(lua: &Lua, args: MultiValue) -> LuteResult<impl Future<Output = LuteResult<Table>> + use<>> {
    if args.len() > 1 {
        return fail("listdir: too many arguments supplied\n");
    }
    let path = check_string(lua, &args, 1, "listdir")?;
    let lua = lua.clone();
    Ok(async move {
        let entries = blocking(move || {
            let listing = |error: &io::Error| {
                format!("listdir: Error listing directory {} ({})", shown(&path), uv_strerror(error))
            };
            let reader = std::fs::read_dir(path_of(&path)).or_else(|error| refused(listing(&error)))?;
            let mut entries = Vec::new();
            for entry in reader {
                // the system failing to read an entry of a folder it opened: no test can make it
                let entry = entry.map_err(|error| entry_error(&error))?;
                let kind = entry.file_type().map_or("unknown", type_name);
                entries.push((os_bytes(&entry.file_name()), kind));
            }
            entries.sort();
            Ok(entries)
        })
        .await?;
        let table = lua.create_table_with_capacity(entries.len(), 0)?;
        for (name, kind) in entries {
            let entry = lua.create_table_with_capacity(0, 2)?;
            entry.raw_set("name", lua.create_string(name)?)?;
            entry.raw_set("type", kind)?;
            table.raw_push(entry)?;
        }
        Ok(table)
    })
}

/// The error of an entry of a folder that could not be read.
fn entry_error(error: &io::Error) -> LuteError {
    LuteError::Plain(format!("listdir: Error reading directory entry ({})", uv_strerror(error)))
}

// ---- watching ----

/// A watcher `watch` returns: the system's watch, and the scheduler's hold that keeps a run alive while it is open.
/// Closed by `close` or when the collector takes it, as Lute's handle is.
struct WatchHandle(Mutex<Option<(notify::RecommendedWatcher, scheduler::Hold)>>);

impl UserData for WatchHandle {
    fn add_fields<F: mlua::UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field("__type", "WatchHandle");
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("close", |_, this, ()| {
            let watch = this.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
            drop(watch);
            Ok(())
        });
    }
}

/// What libuv reports of an event (`UV_RENAME`, `UV_CHANGE`): an entry that appears, goes or is renamed is a rename,
/// anything else that alters it a change. An access alone is not reported.
fn events(kind: notify::EventKind) -> Option<(bool, bool)> {
    use notify::EventKind;
    use notify::event::ModifyKind;
    match kind {
        EventKind::Access(_) => None,
        EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)) => {
            Some((true, false))
        }
        EventKind::Modify(_) | EventKind::Any | EventKind::Other => Some((false, true)),
    }
}

/// `luaL_checktype(L, index, LUA_TFUNCTION)`.
fn check_function(args: &MultiValue, index: usize, function: &str) -> LuteResult<mlua::Function> {
    match args.get(index - 1) {
        Some(Value::Function(callback)) => Ok(callback.clone()),
        Some(other) => fail(format!(
            "invalid argument #{index} to '{function}' (function expected, got {})",
            other.type_name()
        )),
        None => fail(format!("missing argument #{index} to '{function}' (function expected)")),
    }
}

/// A watch error as libuv words it (`uv_strerror`).
fn watch_error(error: &notify::Error) -> String {
    match &error.kind {
        notify::ErrorKind::Io(error) => uv_strerror(error),
        notify::ErrorKind::PathNotFound => "no such file or directory".to_owned(),
        notify::ErrorKind::MaxFilesWatch => "no space left on device".to_owned(),
        _ => "unknown error".to_owned(),
    }
}

/// `watch(path, callback)`: calls `callback(filename, { rename, change })` on a thread of its own for each change to
/// `path` (an entry of a folder, or the file itself); a handle with `close`.
fn watch(lua: &Lua, args: MultiValue) -> LuteResult<AnyUserData> {
    let path = check_string(lua, &args, 1, "watch")?;
    let callback = check_function(&args, 2, "watch")?;
    let (hold, callbacks) = scheduler::hold(lua, callback)?;
    let made = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let Ok(event) = event else { return };
        let Some((rename, change)) = events(event.kind) else { return };
        for changed in &event.paths {
            let name = changed.file_name().map_or_else(Vec::new, os_bytes);
            callbacks.call(move |lua| {
                let event = lua.create_table_with_capacity(0, 2)?;
                event.raw_set("rename", rename)?;
                event.raw_set("change", change)?;
                Ok(MultiValue::from_iter([Value::String(lua.create_string(name)?), Value::Table(event)]))
            });
        }
    });
    // its error is the system refusing a watcher (out of inotify instances), which no test can make it do
    let mut watcher = made.or_else(|error| fail(watch_error(&error)))?;
    watcher
        .watch(&path_of(&path), notify::RecursiveMode::NonRecursive)
        .or_else(|error| fail(watch_error(&error)))?;
    Ok(lua.create_userdata(WatchHandle(Mutex::new(Some((watcher, hold)))))?)
}

/// A name's bytes as the system holds them.
fn os_bytes(name: &OsStr) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        name.as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        name.to_string_lossy().into_owned().into_bytes()
    }
}

#[cfg(test)]
mod tests {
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
        assert_eq!(
            caught(&lua, "fs.listdir('a', 'b')"),
            "main.luau:1: listdir: too many arguments supplied\n"
        );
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
            .load(
                r#"return table.concat({ fs.type("/dev/null"), fs.type("/dev"), fs.type("/etc/hosts") }, ",")"#,
            )
            .eval_now()
            .unwrap();
        assert_eq!(kinds, "char,dir,file");
        let fifo = dir.join("fifo");
        assert!(std::process::Command::new("mkfifo").arg(&fifo).status().unwrap().success());
        let socket = std::os::unix::net::UnixListener::bind(dir.join("sock")).unwrap();
        let more: String = lua
            .load(r#"return fs.type(dir .. "/fifo") .. "," .. fs.type(dir .. "/sock")"#)
            .eval_now()
            .unwrap();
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
                eprintln!(
                    "the read missed the end of the pipe (macOS): the writer opens it again and closes it"
                );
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

    /// A block device is named `block`, as Lute names it (where the system has one to look at).
    #[cfg(unix)]
    #[test]
    fn a_block_device_is_named_block() {
        use std::os::unix::fs::FileTypeExt as _;
        let devices = std::fs::read_dir("/dev").unwrap().filter_map(Result::ok);
        let block =
            devices.filter_map(|entry| entry.metadata().ok()).find(|meta| meta.file_type().is_block_device());
        if let Some(block) = block {
            assert_eq!(super::type_name(block.file_type()), "block");
        }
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

    /// An entry of a folder that cannot be read is worded as Lute words it.
    #[test]
    fn an_unreadable_entry_is_worded_as_lute_words_it() {
        let error = super::entry_error(&std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        assert!(
            matches!(error, super::LuteError::Plain(text) if text == "listdir: Error reading directory entry (permission denied)")
        );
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
}
