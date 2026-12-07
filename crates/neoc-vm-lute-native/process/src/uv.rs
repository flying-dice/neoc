//! What Lute's C++ reads and words as Luau's auxiliary library and libuv do: string arguments (`luaL_checkstring`),
//! strings as C reads them, and libuv's text for a system error (`uv_strerror`).

use std::ffi::OsString;
use std::io;

use neoc_vm_core::lute::{LuteError, LuteResult};
use neoc_vm_core::mlua::{Lua, Value};

/// `luaL_checkstring` on a value that is there: a string, or a number converted to one; its bytes. Otherwise
/// `luaL_typeerror`'s message for argument `index` of `function` (Lute reads option fields at `-1`, so their errors
/// say `#-1`).
pub fn check_string(lua: &Lua, value: Value, index: i32, function: &str) -> LuteResult<Vec<u8>> {
    let got = match value {
        Value::String(text) => return Ok(text.as_bytes().to_vec()),
        // a number always makes a string
        number @ (Value::Integer(_) | Value::Number(_)) => {
            return Ok(lua.coerce_string(number)?.map_or_else(Vec::new, |text| text.as_bytes().to_vec()));
        }
        other => other.type_name(),
    };
    Err(LuteError::Located(format!("invalid argument #{index} to '{function}' (string expected, got {got})")))
}

/// `luaL_checkstring(L, index)` (1-based) on a call's arguments: as [`check_string`], and `luaL_typeerror`'s
/// `missing argument` when the call passed fewer.
pub fn check_arg(lua: &Lua, args: &[Value], index: usize, function: &str) -> LuteResult<Vec<u8>> {
    let Some(value) = args.get(index - 1).cloned() else {
        return Err(LuteError::Located(format!(
            "missing argument #{index} to '{function}' (string expected)"
        )));
    };
    check_string(lua, value, i32::try_from(index).unwrap_or(i32::MAX), function)
}

/// A string as C code reads it from `luaL_checkstring`'s `const char*` (into a `std::string`, or `setenv`): up to its
/// first NUL byte.
pub fn c_str(mut bytes: Vec<u8>) -> Vec<u8> {
    if let Some(end) = bytes.iter().position(|byte| *byte == 0) {
        bytes.truncate(end);
    }
    bytes
}

/// Bytes as the system's string: as they are on Unix, as UTF-8 elsewhere (libuv converts to UTF-16 from UTF-8).
pub fn os_string(bytes: Vec<u8>) -> OsString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt as _;
        OsString::from_vec(bytes)
    }
    #[cfg(not(unix))]
    {
        OsString::from(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// The system's string as bytes: as they are on Unix, as UTF-8 elsewhere (libuv converts from UTF-16 to UTF-8).
pub fn os_bytes(text: &std::ffi::OsStr) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        text.as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        text.to_string_lossy().into_owned().into_bytes()
    }
}

/// libuv's text (`uv_strerror`) for each error number that finding a folder or a program, and starting and reading a
/// process, can meet. A table, not a `match`: it is data, read by one lookup.
#[cfg(unix)]
const UV_TEXT: [(rustix::io::Errno, &str); 19] = {
    use rustix::io::Errno;
    [
        (Errno::ACCESS, "permission denied"),
        (Errno::PERM, "operation not permitted"),
        (Errno::NOENT, "no such file or directory"),
        (Errno::NOTDIR, "not a directory"),
        (Errno::ISDIR, "illegal operation on a directory"),
        (Errno::INVAL, "invalid argument"),
        (Errno::BADF, "bad file descriptor"),
        (Errno::LOOP, "too many symbolic links encountered"),
        (Errno::NAMETOOLONG, "name too long"),
        (Errno::NOMEM, "not enough memory"),
        (Errno::TXTBSY, "text file is busy"),
        (Errno::NOEXEC, "exec format error"),
        (Errno::TOOBIG, "argument list too long"),
        (Errno::MFILE, "too many open files"),
        (Errno::NFILE, "file table overflow"),
        (Errno::AGAIN, "resource temporarily unavailable"),
        (Errno::PIPE, "broken pipe"),
        (Errno::IO, "i/o error"),
        (Errno::FAULT, "bad address in system call argument"),
    ]
};

/// libuv's text for each kind of error the system's codes map to elsewhere (Windows, `uv_translate_sys_error`).
#[cfg(not(unix))]
const UV_TEXT: [(io::ErrorKind, &str); 6] = [
    (io::ErrorKind::NotFound, "no such file or directory"),
    (io::ErrorKind::PermissionDenied, "permission denied"),
    (io::ErrorKind::InvalidInput, "invalid argument"),
    (io::ErrorKind::NotADirectory, "not a directory"),
    (io::ErrorKind::BrokenPipe, "broken pipe"),
    (io::ErrorKind::OutOfMemory, "not enough memory"),
];

/// libuv's text for an I/O error (`uv_strerror`): on Unix by its error number (an error that carries none has no
/// libuv code, and is an unknown error), elsewhere by its kind.
pub fn strerror(error: &io::Error) -> String {
    #[cfg(unix)]
    let key = error.raw_os_error().map(rustix::io::Errno::from_raw_os_error);
    #[cfg(not(unix))]
    let key = Some(error.kind());
    let known = UV_TEXT.iter().find(|(code, _)| Some(*code) == key);
    known.map_or("unknown error", |(_, text)| text).to_owned()
}

#[cfg(test)]
#[path = "uv_tests.rs"]
mod tests;
