//! `@lute/fs`, as Lute's `lute/fs/src/fs.cpp` and `fs_impl.cpp` build it (`luteopen_fs`): a read-only table of
//! functions over files and folders.
//!
//! Each function behaves as Lute's C++ does where that differs from its `.luau` definitions: a handle is opened with
//! the flags Lute derives from the mode string (so `"x"` is a read-only handle on a new file and `"a"` does not
//! create), errors are raised as plain messages (`Error opening file <path>: <libuv's text>`), and a listing is
//! sorted as libuv's `scandir` sorts it. Only what neoc implements is in the table. Absent until built, not imitated:
//! `watch` (it calls back through Lute's scheduler, which is step 8's `task`), and the `created`, `accessed` and
//! `modified` fields of `stat` (they are `@lute/time` durations, step 7). Lute's functions yield to its scheduler
//! while libuv works; here each runs to completion in the call, which a script cannot tell apart.

#![allow(clippy::needless_pass_by_value)] // mlua hands a function its arguments by value

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use neoc_vm_core::mlua::{self, AnyUserData, Lua, MultiValue, Table, UserData, Value};

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "fs", open }
}

/// An open file. Lute hands scripts a light userdata holding a descriptor; closing it leaves the handle refusing use.
struct Handle(Mutex<Option<File>>);

impl UserData for Handle {}

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let fs = lua.create_table()?;
    fs.raw_set("open", lua.create_function(open_file)?)?;
    fs.raw_set("read", lua.create_function(read)?)?;
    fs.raw_set("write", lua.create_function(write)?)?;
    fs.raw_set("close", lua.create_function(close)?)?;
    fs.raw_set("remove", lua.create_function(remove)?)?;
    fs.raw_set("stat", lua.create_function(stat)?)?;
    fs.raw_set("exists", lua.create_function(exists)?)?;
    fs.raw_set("type", lua.create_function(type_of)?)?;
    fs.raw_set("link", lua.create_function(link)?)?;
    fs.raw_set("symlink", lua.create_function(symlink)?)?;
    fs.raw_set("copy", lua.create_function(copy)?)?;
    fs.raw_set("mkdir", lua.create_function(mkdir)?)?;
    fs.raw_set("listdir", lua.create_function(listdir)?)?;
    fs.raw_set("rmdir", lua.create_function(rmdir)?)?;
    fs.set_readonly(true);
    Ok(fs)
}

// ---- arguments, as Lute's `luaL_check*` and argument counts read them ----

/// Raises `message` as `luaL_errorL` raises it from a C function: the text alone.
fn fail<T>(message: impl Into<String>) -> mlua::Result<T> {
    Err(mlua::Error::runtime(message.into()))
}

/// `luaL_checkstring(L, index)` (1-based): a string, or a number converted to one; the string's bytes.
fn check_string(lua: &Lua, args: &MultiValue, index: usize, function: &str) -> mlua::Result<Vec<u8>> {
    let value = args.get(index - 1).cloned();
    let got = match value {
        Some(Value::String(text)) => return Ok(text.as_bytes().to_vec()),
        Some(number @ (Value::Integer(_) | Value::Number(_))) => {
            if let Some(text) = lua.coerce_string(number)? {
                return Ok(text.as_bytes().to_vec());
            }
            "number"
        }
        Some(other) => other.type_name(),
        None => "no value",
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

/// libuv's text for an I/O error (`uv_strerror`).
fn uv_strerror(error: &io::Error) -> String {
    #[cfg(unix)]
    if let Some(code) = error.raw_os_error() {
        use rustix::io::Errno;
        let errno = Errno::from_raw_os_error(code);
        let text = match errno {
            Errno::ACCESS => "permission denied",
            Errno::PERM => "operation not permitted",
            Errno::NOENT => "no such file or directory",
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
            _ => "unknown error",
        };
        return text.to_owned();
    }
    match error.kind() {
        io::ErrorKind::NotFound => "no such file or directory",
        io::ErrorKind::PermissionDenied => "permission denied",
        io::ErrorKind::AlreadyExists => "file already exists",
        io::ErrorKind::InvalidInput => "invalid argument",
        _ => "unknown error",
    }
    .to_owned()
}

// ---- handles ----

/// `getFileHandle`: the handle at argument 1, or Lute's refusal.
fn handle_of(args: &MultiValue) -> mlua::Result<AnyUserData> {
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

/// The same on a system without `open(2)`: the access std can express.
#[cfg(not(unix))]
fn open_with(path: &Path, flags: &Flags) -> io::Result<File> {
    let write = flags.has(WRITE_ONLY) || flags.has(READ_WRITE);
    let mut options = std::fs::OpenOptions::new();
    options
        .read(flags.has(READ_WRITE) || !flags.has(WRITE_ONLY))
        .write(write && !flags.has(APPEND))
        .append(flags.has(APPEND))
        .truncate(flags.has(TRUNCATE))
        .create(flags.has(CREATE) && !flags.has(EXCLUSIVE))
        .create_new(flags.has(EXCLUSIVE) && write);
    options.open(path)
}

/// `open(path, mode?)`: opens `path`, `mode` defaulting to `"r"`.
fn open_file(lua: &Lua, args: MultiValue) -> mlua::Result<AnyUserData> {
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
    match open_with(&path_of(&path), &flags) {
        Ok(file) => lua.create_userdata(Handle(Mutex::new(Some(file)))),
        Err(error) => fail(format!("Error opening file {}: {}", shown(&path), uv_strerror(&error))),
    }
}

/// `read(handle)`: the rest of the file from the handle's position, to its end.
fn read(lua: &Lua, args: MultiValue) -> mlua::Result<mlua::LuaString> {
    let data = handle_of(&args)?;
    let handle = data.borrow::<Handle>()?;
    let mut guard = handle.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(file) = guard.as_mut() else {
        return fail("File handle is closed");
    };
    let mut bytes = Vec::new();
    match file.read_to_end(&mut bytes) {
        Ok(_) => lua.create_string(bytes),
        Err(error) => fail(format!("Error reading file: {}", uv_strerror(&error))),
    }
}

/// `write(handle, contents)`: writes all of `contents` at the handle's position (the end, for an appending one).
fn write(lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    let data = handle_of(&args)?;
    let contents = check_string(lua, &args, 2, "write")?;
    let handle = data.borrow::<Handle>()?;
    let mut guard = handle.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(file) = guard.as_mut() else {
        return fail("File handle is closed");
    };
    file.write_all(&contents).or_else(|error| fail(format!("Error writing file: {}", uv_strerror(&error))))
}

/// `close(handle)`: closes the handle; closing it again is an error.
fn close(_lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    let data = handle_of(&args)?;
    let handle = data.borrow::<Handle>()?;
    let mut guard = handle.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    match guard.take() {
        Some(file) => {
            drop(file);
            Ok(())
        }
        None => fail("File handle is already closed"),
    }
}

// ---- paths ----

/// `remove(path)`: unlinks a file (a folder is refused, as `unlink` refuses it).
fn remove(lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    if args.is_empty() {
        return fail("Error: no file supplied\n");
    }
    if args.len() > 1 {
        return fail("Error: too many arguments supplied\n");
    }
    let path = check_string(lua, &args, 1, "remove")?;
    std::fs::remove_file(path_of(&path))
        .or_else(|error| fail(format!("Error removing file {}: {}", shown(&path), uv_strerror(&error))))
}

/// `mkdir(path)`: creates one folder, mode 0777 under the umask.
fn mkdir(lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    if args.len() != 1 {
        return fail("Error: expected 1 argument\n");
    }
    let path = check_string(lua, &args, 1, "mkdir")?;
    std::fs::create_dir(path_of(&path))
        .or_else(|error| fail(format!("Error creating directory {}: {}", shown(&path), uv_strerror(&error))))
}

/// `rmdir(path)`: removes an empty folder.
fn rmdir(lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    if args.is_empty() {
        return fail("rmdir: no path supplied\n");
    }
    if args.len() > 1 {
        return fail("rmdir: too many arguments supplied\n");
    }
    let path = check_string(lua, &args, 1, "rmdir")?;
    std::fs::remove_dir(path_of(&path))
        .or_else(|error| fail(format!("Error removing directory {}: {}", shown(&path), uv_strerror(&error))))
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

/// `stat(path)`: `{ type, size, permissions = { readonly } }` of what `path` leads to (links are followed).
/// `created`, `accessed` and `modified` are absent: they are `@lute/time` durations.
fn stat(lua: &Lua, args: MultiValue) -> mlua::Result<Table> {
    let path = check_string(lua, &args, 1, "stat")?;
    let metadata = std::fs::metadata(path_of(&path)).or_else(|error| {
        fail(format!("Error getting metadata of file {}: {}", shown(&path), uv_strerror(&error)))
    })?;
    let table = lua.create_table_with_capacity(0, 3)?;
    table.raw_set("type", type_name(metadata.file_type()))?;
    // Lute converts the size to a double, "fine unless the file is 9 petabytes".
    #[allow(clippy::cast_precision_loss)]
    table.raw_set("size", metadata.len() as f64)?;
    let permissions = lua.create_table_with_capacity(0, 1)?;
    permissions.raw_set("readonly", is_readonly(&metadata))?;
    table.raw_set("permissions", permissions)?;
    Ok(table)
}

/// `exists(path)`: whether `path` leads to something (`access(F_OK)`); only "no such entry" is a plain `false`.
fn exists(lua: &Lua, args: MultiValue) -> mlua::Result<bool> {
    if args.len() > 1 {
        return fail("exists: too many arguments supplied\n");
    }
    let path = check_string(lua, &args, 1, "exists")?;
    match std::fs::metadata(path_of(&path)) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => {
            fail(format!("exists: Error checking existence of {}: {}", shown(&path), uv_strerror(&error)))
        }
    }
}

/// `type(path)`: what `path` leads to: `file`, `dir`, `char`, `block`, `fifo`, `socket` or `unknown`.
fn type_of(lua: &Lua, args: MultiValue) -> mlua::Result<&'static str> {
    let path = check_string(lua, &args, 1, "type")?;
    let metadata = std::fs::metadata(path_of(&path)).or_else(|error| {
        fail(format!("Error getting type of file {}: {}", shown(&path), uv_strerror(&error)))
    })?;
    Ok(type_name(metadata.file_type()))
}

/// The two paths of `link`, `symlink` and `copy`, after Lute's argument-count check.
fn pair(lua: &Lua, args: &MultiValue, function: &str) -> mlua::Result<(Vec<u8>, Vec<u8>)> {
    if args.len() > 2 {
        return fail(format!("{function}: too many arguments supplied\n"));
    }
    Ok((check_string(lua, args, 1, function)?, check_string(lua, args, 2, function)?))
}

/// `link(path, dest)`: a hard link at `dest` to `path`.
fn link(lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    let (path, dest) = pair(lua, &args, "link")?;
    std::fs::hard_link(path_of(&path), path_of(&dest)).or_else(|error| {
        fail(format!(
            "link: Error creating link from {} to {}: {}",
            shown(&path),
            shown(&dest),
            uv_strerror(&error)
        ))
    })
}

/// `symlink(path, dest)`: a symbolic link at `dest` that says `path`.
fn symlink(lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    let (path, dest) = pair(lua, &args, "symlink")?;
    make_symlink(&path_of(&path), &path_of(&dest)).or_else(|error| {
        fail(format!(
            "symlink: Error creating symlink from {} to {}: {}",
            shown(&path),
            shown(&dest),
            uv_strerror(&error)
        ))
    })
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
fn copy(lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    let (path, dest) = pair(lua, &args, "copy")?;
    std::fs::copy(path_of(&path), path_of(&dest)).map(drop).or_else(|error| {
        fail(format!(
            "copy: Error copying file from {} to {}: {}",
            shown(&path),
            shown(&dest),
            uv_strerror(&error)
        ))
    })
}

/// `listdir(path)`: `{ { name, type } }` for the entries of a folder, sorted by name as `scandir`'s `alphasort` sorts
/// in the C locale, a link reported as `link`.
fn listdir(lua: &Lua, args: MultiValue) -> mlua::Result<Table> {
    if args.len() > 1 {
        return fail("listdir: too many arguments supplied\n");
    }
    let path = check_string(lua, &args, 1, "listdir")?;
    let listing = |error: &io::Error| {
        format!("listdir: Error listing directory {} ({})", shown(&path), uv_strerror(error))
    };
    let reader = std::fs::read_dir(path_of(&path)).or_else(|error| fail(listing(&error)))?;
    let mut entries = Vec::new();
    for entry in reader {
        let entry = entry.map_err(|error| {
            mlua::Error::runtime(format!("listdir: Error reading directory entry ({})", uv_strerror(&error)))
        })?;
        let kind = entry.file_type().map_or("unknown", type_name);
        entries.push((os_bytes(&entry.file_name()), kind));
    }
    entries.sort();
    let table = lua.create_table_with_capacity(entries.len(), 0)?;
    for (name, kind) in entries {
        let entry = lua.create_table_with_capacity(0, 2)?;
        entry.raw_set("name", lua.create_string(name)?)?;
        entry.raw_set("type", kind)?;
        table.raw_push(entry)?;
    }
    Ok(table)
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

    fn error(lua: &mlua::Lua, code: &str) -> String {
        lua.load(code).exec().unwrap_err().to_string()
    }

    #[test]
    fn the_table_is_read_only_and_holds_only_what_is_built() {
        let lua = mlua::Lua::new();
        let fs = open(&lua).unwrap();
        assert!(fs.is_readonly());
        for name in [
            "open", "read", "write", "close", "remove", "stat", "exists", "type", "link", "symlink", "copy",
            "mkdir", "listdir", "rmdir",
        ] {
            assert!(fs.get::<mlua::Function>(name).is_ok(), "{name}");
        }
        for name in ["watch", "readIntoBuffer"] {
            assert!(fs.get::<mlua::Value>(name).unwrap().is_nil(), "{name}");
        }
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
        .exec()
        .unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn modes_open_as_lute_opens_them() {
        let (lua, dir) = lua("modes");
        // `x` makes the file and the handle can only read; `a` does not create; `x` refuses an existing file.
        let e = error(&lua, r#"local h = fs.open(dir .. "/x", "x"); fs.write(h, "no")"#);
        assert!(e.contains("Error writing file: bad file descriptor"), "{e}");
        let e = error(&lua, r#"fs.open(dir .. "/x", "x")"#);
        assert!(e.contains("file already exists"), "{e}");
        let e = error(&lua, r#"fs.open(dir .. "/none", "a")"#);
        assert!(e.contains("no such file or directory"), "{e}");
        let e = error(&lua, r#"fs.open(dir .. "/x", "q")"#);
        assert!(e.contains("Error decoding mode: q\n"), "{e}");
        lua.load(
            r#"
            local h = fs.open(dir .. "/a", "w") fs.write(h, "one") fs.close(h)
            h = fs.open(dir .. "/a", "a") fs.write(h, "two") fs.close(h)
            h = fs.open(dir .. "/a", "r+") assert(fs.read(h) == "onetwo") fs.close(h)
        "#,
        )
        .exec()
        .unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn errors_are_lutes_messages() {
        let (lua, dir) = lua("errors");
        let path = dir.to_string_lossy();
        let e = error(&lua, r#"fs.open(dir .. "/none")"#);
        assert!(
            e.starts_with(&format!(
                "runtime error: Error opening file {path}/none: no such file or directory\n"
            )),
            "{e}"
        );
        let e = error(&lua, r"fs.mkdir(dir)");
        assert!(e.contains(&format!("Error creating directory {path}: file already exists")), "{e}");
        assert!(error(&lua, "fs.open()").contains("Error: no file supplied\n"));
        assert!(error(&lua, "fs.remove(1, 2)").contains("Error: too many arguments supplied\n"));
        assert!(
            error(&lua, "fs.stat(nil)").contains("invalid argument #1 to 'stat' (string expected, got nil)")
        );
        assert!(error(&lua, "fs.read(1)").contains("Error: expected file handle"));
        let e = error(&lua, r#"local h = fs.open(dir .. "/c", "w") fs.close(h) fs.close(h)"#);
        assert!(e.contains("File handle is already closed"), "{e}");
        let e = error(&lua, r#"local h = fs.open(dir .. "/c") fs.close(h) fs.read(h)"#);
        assert!(e.contains("File handle is closed"), "{e}");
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
            assert(fs.type(dir .. "/soft") == "file" and fs.type(dir .. "/sub") == "dir")
            local names, types = {}, {}
            for _, entry in fs.listdir(dir) do names[#names + 1] = entry.name types[entry.name] = entry.type end
            assert(table.concat(names, ",") == "b.txt,copy,hard,soft,sub", table.concat(names, ","))
            assert(types.soft == "link" and types.sub == "dir" and types["b.txt"] == "file")
        "#,
        )
        .exec()
        .unwrap();
        let e = error(&lua, r"fs.rmdir(dir)");
        assert!(e.contains("directory not empty"), "{e}");
        lua.load(r#"fs.rmdir(dir .. "/sub")"#).exec().unwrap();
        let e = error(&lua, r#"fs.link(dir .. "/none", dir .. "/x")"#);
        assert!(e.contains("link: Error creating link from"), "{e}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_module_is_registered_at_lute_fs() {
        assert!(neoc_vm_core::lute::module("fs").is_some());
    }
}
