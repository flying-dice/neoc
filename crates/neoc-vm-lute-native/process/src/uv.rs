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
        number @ (Value::Integer(_) | Value::Number(_)) => {
            if let Some(text) = lua.coerce_string(number)? {
                return Ok(text.as_bytes().to_vec());
            }
            "number"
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

/// libuv's text for an I/O error (`uv_strerror`), for the errors starting and reading a process can meet.
pub fn strerror(error: &io::Error) -> String {
    #[cfg(unix)]
    if let Some(code) = error.raw_os_error() {
        use rustix::io::Errno;
        let text = match Errno::from_raw_os_error(code) {
            Errno::ACCESS => "permission denied",
            Errno::PERM => "operation not permitted",
            Errno::NOENT => "no such file or directory",
            Errno::NOTDIR => "not a directory",
            Errno::ISDIR => "illegal operation on a directory",
            Errno::INVAL => "invalid argument",
            Errno::BADF => "bad file descriptor",
            Errno::LOOP => "too many symbolic links encountered",
            Errno::NAMETOOLONG => "name too long",
            Errno::NOMEM => "not enough memory",
            Errno::TXTBSY => "text file is busy",
            Errno::NOEXEC => "exec format error",
            Errno::TOOBIG => "argument list too long",
            Errno::MFILE => "too many open files",
            Errno::NFILE => "file table overflow",
            Errno::AGAIN => "resource temporarily unavailable",
            Errno::PIPE => "broken pipe",
            Errno::IO => "i/o error",
            Errno::FAULT => "bad address in system call argument",
            _ => "unknown error",
        };
        return text.to_owned();
    }
    // Elsewhere (Windows) by kind, as libuv maps the system's codes (`uv_translate_sys_error`).
    match error.kind() {
        io::ErrorKind::NotFound => "no such file or directory",
        io::ErrorKind::PermissionDenied => "permission denied",
        io::ErrorKind::InvalidInput => "invalid argument",
        io::ErrorKind::NotADirectory => "not a directory",
        io::ErrorKind::BrokenPipe => "broken pipe",
        io::ErrorKind::OutOfMemory => "not enough memory",
        _ => "unknown error",
    }
    .to_owned()
}

/// Runs `work`, which blocks the thread, without starving the runtime's other tasks when it runs on a worker of a
/// multi-threaded runtime (`block_in_place`); elsewhere it simply runs. Lute yields to its scheduler instead; until
/// neoc's Lute scheduler (step 8) the script waits in the call.
pub fn blocking<T>(work: impl FnOnce() -> T) -> T {
    let multi_threaded = tokio::runtime::Handle::try_current()
        .is_ok_and(|handle| handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread);
    if multi_threaded { tokio::task::block_in_place(work) } else { work() }
}

#[cfg(test)]
mod tests {
    use super::{blocking, c_str, check_arg, check_string, os_bytes, os_string, strerror};

    #[test]
    fn a_string_ends_at_its_first_nul_as_c_reads_it() {
        assert_eq!(c_str(b"a\0b".to_vec()), b"a");
        assert_eq!(c_str(b"ab".to_vec()), b"ab");
    }

    #[test]
    fn arguments_are_read_as_luau_check_string_reads_them() {
        use neoc_vm_core::mlua::{Lua, Value};
        let lua = Lua::new();
        let text = |value: Value| check_string(&lua, value, 2, "f");
        assert_eq!(text(Value::String(lua.create_string("a\0b").unwrap())).unwrap(), b"a\0b");
        assert_eq!(text(Value::Integer(12)).unwrap(), b"12");
        assert_eq!(text(Value::Number(1.5)).unwrap(), b"1.5");
        let refused = |value: Value| match text(value) {
            Err(neoc_vm_core::lute::LuteError::Located(message)) => message,
            _ => String::from("not refused"),
        };
        assert_eq!(refused(Value::Nil), "invalid argument #2 to 'f' (string expected, got nil)");
        assert_eq!(
            refused(Value::Boolean(true)),
            "invalid argument #2 to 'f' (string expected, got boolean)"
        );
        let args = [Value::Integer(7)];
        assert_eq!(check_arg(&lua, &args, 1, "g").unwrap(), b"7");
        let missing = match check_arg(&lua, &args, 2, "g") {
            Err(neoc_vm_core::lute::LuteError::Located(message)) => message,
            _ => String::from("not refused"),
        };
        assert_eq!(missing, "missing argument #2 to 'g' (string expected)");
    }

    #[test]
    fn system_strings_round_trip_as_bytes() {
        let bytes = b"caf\xc3\xa9".to_vec();
        assert_eq!(os_bytes(&os_string(bytes.clone())), bytes);
    }

    #[test]
    fn blocking_work_runs_on_a_worker_of_a_multi_threaded_runtime_too() {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).build().unwrap();
        let answer = runtime.block_on(async { tokio::spawn(async { blocking(|| 6 * 7) }).await.unwrap() });
        assert_eq!(answer, 42);
        assert_eq!(blocking(|| 1), 1);
    }

    #[cfg(unix)]
    #[test]
    fn every_error_number_has_libuvs_wording() {
        use rustix::io::Errno;
        for (errno, text) in [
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
            (Errno::DOM, "unknown error"),
        ] {
            assert_eq!(strerror(&std::io::Error::from_raw_os_error(errno.raw_os_error())), text);
        }
    }

    #[test]
    fn system_errors_are_worded_as_libuv_words_them() {
        assert_eq!(
            strerror(&std::io::Error::from(std::io::ErrorKind::NotFound)),
            "no such file or directory"
        );
        #[cfg(unix)]
        assert_eq!(strerror(&std::io::Error::from_raw_os_error(2)), "no such file or directory");
    }
}
