//! Unit tests of `uv.rs`: arguments read and errors worded as Luau and libuv do.

use super::{c_str, check_arg, check_string, os_bytes, os_string, strerror};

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
    assert_eq!(refused(Value::Boolean(true)), "invalid argument #2 to 'f' (string expected, got boolean)");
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

/// On Unix libuv words error numbers, so an error that carries none is unknown to it; elsewhere it words the kind.
#[test]
fn system_errors_are_worded_as_libuv_words_them() {
    let by_kind = strerror(&std::io::Error::from(std::io::ErrorKind::NotFound));
    let other = strerror(&std::io::Error::from(std::io::ErrorKind::Other));
    if cfg!(unix) {
        assert_eq!(by_kind, "unknown error");
        assert_eq!(strerror(&std::io::Error::from_raw_os_error(2)), "no such file or directory");
    } else {
        assert_eq!(by_kind, "no such file or directory");
    }
    assert_eq!(other, "unknown error");
}
