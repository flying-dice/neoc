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

impl UserData for Handle {
    /// Lute's handle is a light userdata, which `typeof` calls `userdata`.
    fn add_fields<F: mlua::UserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field("__type", "userdata");
    }
}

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
        // coverage-unit-only: the join fails only when the work panicked, which no call's work does; a script cannot make it and a test substitutes work that panics. Unit test: `tests::blocking_work_that_panics_is_refused`
        Err(error) => refused(error.to_string()),
    }
}

/// `luaL_checkstring(L, index)` (1-based) as Lute's C++ reads it into a `const char*`: the string up to its first NUL
/// byte, which is all a path or a mode has (`fs.open("a\0b")` opens `a`, and the message names `a`).
fn check_string(lua: &Lua, args: &MultiValue, index: usize, function: &str) -> LuteResult<Vec<u8>> {
    let mut bytes = check_bytes(lua, args, index, function)?;
    if let Some(nul) = bytes.iter().position(|&byte| byte == 0) {
        bytes.truncate(nul);
    }
    Ok(bytes)
}

/// `luaL_checklstring(L, index)` (1-based): a string, or a number converted to one; the string's bytes. Otherwise
/// `luaL_typeerror`'s message: `invalid argument` for a value of another type, `missing argument` for none.
fn check_bytes(lua: &Lua, args: &MultiValue, index: usize, function: &str) -> LuteResult<Vec<u8>> {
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

/// libuv's text for each system code a file call meets. On Unix libuv's code is the errno itself, negated.
#[cfg(unix)]
const ERRNO_TEXTS: [(rustix::io::Errno, &str); 28] = {
    use rustix::io::Errno;
    [
        (Errno::ACCESS, "permission denied"),
        (Errno::PERM, "operation not permitted"),
        (Errno::NOENT, NO_ENTRY),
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
        (Errno::PIPE, "broken pipe"),
    ]
};

/// libuv's text for a system code (`unknown error` for one it has no name for).
#[cfg(unix)]
fn system_text(code: i32) -> &'static str {
    let errno = rustix::io::Errno::from_raw_os_error(code);
    ERRNO_TEXTS.iter().find(|(known, _)| *known == errno).map_or("unknown error", |(_, text)| text)
}

/// On Windows libuv translates the system's code first (`uv_translate_sys_error`).
#[cfg(not(unix))]
fn system_text(code: i32) -> &'static str {
    windows::text(code)
}

/// libuv's text for the code each kind of error stands for, for an error that carries no system code.
const KIND_TEXTS: [(io::ErrorKind, &str); 7] = [
    (io::ErrorKind::NotFound, NO_ENTRY),
    (io::ErrorKind::PermissionDenied, "permission denied"),
    (io::ErrorKind::AlreadyExists, "file already exists"),
    (io::ErrorKind::InvalidInput, "invalid argument"),
    (io::ErrorKind::DirectoryNotEmpty, "directory not empty"),
    (io::ErrorKind::NotADirectory, "not a directory"),
    (io::ErrorKind::ResourceBusy, "resource busy or locked"),
];

/// An error with no system code, by its kind, worded as libuv words the code the kind stands for.
#[rustfmt::skip]
fn kind_text(kind: io::ErrorKind) -> &'static str { KIND_TEXTS.iter().find(|(known, _)| *known == kind).map_or("unknown error", |(_, text)| text) } // coverage-unit-only: only an error that carries no system code gets here, and a script cannot make one: every call's error comes from a system call, which gives a code, and a path is cut at its NUL byte before any call. Unit test: `tests::an_error_without_a_system_code_is_worded_by_its_kind`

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
                // coverage-unit-only: the script's `close` came between the call's check of the handle and the work on the blocking pool, which a script cannot time (its calls are made one after another on its thread); a test hands the work a handle already emptied. Unit test: `tests::a_read_or_write_that_finds_the_file_gone_is_refused_as_closed`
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
    let contents = check_bytes(lua, &args, 2, "write")?;
    drop(data);
    let file = open_handle(&args, "File handle is closed")?;
    Ok(blocking(move || {
        let mut guard = file.lock();
        let Some(file) = guard.as_mut() else {
            // coverage-unit-only: as in `read`, a `close` between the call's check and its work. Unit test: `tests::a_read_or_write_that_finds_the_file_gone_is_refused_as_closed`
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

/// What `type_name` asks of an entry's kind: `std::fs::FileType` answers it, and a unit test answers it for kinds no
/// system hands a test (a block device, a whiteout).
trait Kind {
    fn is_dir(&self) -> bool;
    fn is_file(&self) -> bool;
    fn is_symlink(&self) -> bool;
    fn is_char(&self) -> bool;
    fn is_block(&self) -> bool;
    fn is_fifo(&self) -> bool;
    fn is_socket(&self) -> bool;
}

impl Kind for std::fs::FileType {
    fn is_dir(&self) -> bool {
        Self::is_dir(self)
    }
    fn is_file(&self) -> bool {
        Self::is_file(self)
    }
    fn is_symlink(&self) -> bool {
        Self::is_symlink(self)
    }
    #[cfg(unix)]
    fn is_char(&self) -> bool {
        std::os::unix::fs::FileTypeExt::is_char_device(self)
    }
    #[cfg(unix)]
    fn is_block(&self) -> bool {
        std::os::unix::fs::FileTypeExt::is_block_device(self)
    }
    #[cfg(unix)]
    fn is_fifo(&self) -> bool {
        std::os::unix::fs::FileTypeExt::is_fifo(self)
    }
    #[cfg(unix)]
    fn is_socket(&self) -> bool {
        std::os::unix::fs::FileTypeExt::is_socket(self)
    }
    #[cfg(not(unix))]
    fn is_char(&self) -> bool {
        false
    }
    #[cfg(not(unix))]
    fn is_block(&self) -> bool {
        false
    }
    #[cfg(not(unix))]
    fn is_fifo(&self) -> bool {
        false
    }
    #[cfg(not(unix))]
    fn is_socket(&self) -> bool {
        false
    }
}

/// Lute's name for what `mode` says an entry is (`fileModeToType`): checked in its order, symbolic links only for
/// an entry that was not followed.
fn type_name(kind: &impl Kind) -> &'static str {
    if kind.is_dir() {
        "dir"
    } else if kind.is_file() {
        "file"
    } else if kind.is_char() {
        "char"
    } else if kind.is_symlink() {
        "link"
    } else if kind.is_block() {
        // coverage-unit-only except macos: a script needs a block device it may look at, which macOS always has (`/dev/disk0`) and a Linux container or CI runner may not; Windows has none. Unit test: `tests::entry_kinds_are_named_in_lutes_order`
        "block"
    } else if kind.is_fifo() {
        "fifo"
    } else if kind.is_socket() {
        "socket"
    } else {
        // coverage-unit-only: on Unix only a BSD union mount's whiteout entry gets here, and elsewhere (Windows) an entry that is no folder, file or link: nothing a script or a test can make on disk; a unit test names a synthetic kind. Unit test: `tests::entry_kinds_are_named_in_lutes_order`
        "unknown"
    }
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
        // coverage-unit-only: the system keeps no such time (a birth time on a file system or kernel without one), which neither macOS nor the Linux file systems the features run on lack. Unit test: `tests::times_the_system_does_not_keep_or_before_the_epoch`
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
                kind: type_name(&metadata.file_type()),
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
        Ok(type_name(&metadata.file_type()))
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
        // coverage-unit-only except linux: the destination was opened for writing and then refuses `ftruncate` for a reason
        // other than a permission. On macOS a script cannot put the built binary there (it truncates whatever its open
        // accepts for writing); on Linux a container whose system refuses `ftruncate` does, while the copy replaces a
        // file that holds something, and a scenario reaches it there. Windows has no `ftruncate`. Unit test: `tests::a_destination_that_refuses_truncation_fails_the_fill`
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
#[rustfmt::skip]
fn truncation_refused(error: &io::Error, existing: u64) -> bool { error.kind() != io::ErrorKind::PermissionDenied || existing > 0 } // coverage-unit-only except linux: called only when the destination refuses `ftruncate`, which the built binary meets only in a Linux container that refuses the call (see `fill`). Unit test: `tests::a_destination_that_cannot_be_truncated_fails_a_copy_unless_empty_and_refused`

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

/// libuv's words for a folder that cannot be listed.
fn listing_text(path: &[u8], error: &io::Error) -> String {
    format!("listdir: Error listing directory {} ({})", shown(path), uv_strerror(error))
}

/// The entries of an open folder as `name_of` names them. libuv reads the whole folder in `scandir`, so the system
/// failing to read it, once it is open, is the listing's error, not an entry's.
fn collect_entries<T>(
    path: &[u8],
    entries: impl Iterator<Item = io::Result<T>>,
    name_of: impl Fn(T) -> (Vec<u8>, &'static str),
) -> LuteResult<Vec<(Vec<u8>, &'static str)>> {
    let mut named = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) => named.push(name_of(entry)),
            Err(error) => {
                // coverage-unit-only: the system failing to read a folder it has opened (a disk error, a folder removed under the read) cannot be made by a script on macOS, and a filter that refuses `getdents64` stops the Linux container itself. Unit test: `tests::a_folder_that_fails_to_read_is_a_listing_error`
                return refused(listing_text(path, &error));
            }
        }
    }
    Ok(named)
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
            let reader =
                std::fs::read_dir(path_of(&path)).or_else(|error| refused(listing_text(&path, &error)))?;
            let mut entries = collect_entries(&path, reader, |entry| {
                let kind = entry.file_type().map_or("unknown", |kind| type_name(&kind));
                (os_bytes(&entry.file_name()), kind)
            })?;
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
        // coverage-unit-only except linux: macOS's FSEvents reports no access, and notify's Linux backend subscribes to inotify's access events by default, so a script that reads a file in a watched folder reaches it on Linux. Unit test: `tests::watching_what_cannot_be_watched_is_refused_in_lutes_words`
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
        // Luau has one number type; mlua tells an integer from a float
        Some(other) => fail(format!(
            "invalid argument #{index} to '{function}' (function expected, got {})",
            if matches!(other, Value::Integer(_)) { "number" } else { other.type_name() }
        )),
        None => fail(format!("missing argument #{index} to '{function}' (function expected)")),
    }
}

/// A watch error as libuv words it (`uv_strerror`).
fn watch_error(error: &notify::Error) -> String {
    match &error.kind {
        // coverage-unit-only except linux: notify gives the system's own error where inotify refuses the watch (`inotify_add_watch` failing for a reason other than a missing path or its limit), which a Linux container whose system refuses that call makes it do; FSEvents on macOS accepts any path that is there. Unit test: `tests::watching_what_cannot_be_watched_is_refused_in_lutes_words`
        notify::ErrorKind::Io(error) => uv_strerror(error),
        notify::ErrorKind::PathNotFound => "no such file or directory".to_owned(),
        // coverage-unit-only: inotify's limit of watches, which only Linux has and a test cannot lower for the system. Unit test: `tests::watching_what_cannot_be_watched_is_refused_in_lutes_words`
        notify::ErrorKind::MaxFilesWatch => "no space left on device".to_owned(),
        // coverage-unit-only: any other error notify makes (an invalid configuration, a generic one) comes from no call a script makes. Unit test: `tests::watching_what_cannot_be_watched_is_refused_in_lutes_words`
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
#[path = "lib_tests.rs"]
mod tests;
