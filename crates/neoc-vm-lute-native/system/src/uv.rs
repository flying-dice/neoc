//! libuv's text for a system error (`uv_strerror`), as Lute's `luaL_error` words a failed call into the system.

/// libuv's text for each error number the calls this module makes can meet (`gethostname`, `sysctl`). A table, not a
/// `match`: it is data, read by one lookup.
const UV_TEXT: [(rustix::io::Errno, &str); 10] = {
    use rustix::io::Errno;
    [
        (Errno::PERM, "operation not permitted"),
        (Errno::ACCESS, "permission denied"),
        (Errno::NOENT, "no such file or directory"),
        (Errno::INVAL, "invalid argument"),
        (Errno::NOMEM, "not enough memory"),
        (Errno::FAULT, "bad address in system call argument"),
        (Errno::NAMETOOLONG, "name too long"),
        (Errno::NOSYS, "function not implemented"),
        (Errno::INTR, "interrupted system call"),
        (Errno::IO, "i/o error"),
    ]
};

/// libuv's text for the error number `errno`, or `unknown error` for one it has no name for here.
pub fn strerror(errno: i32) -> &'static str {
    let key = rustix::io::Errno::from_raw_os_error(errno);
    UV_TEXT.iter().find(|(code, _)| *code == key).map_or("unknown error", |(_, text)| text)
}

#[cfg(test)]
#[path = "uv_tests.rs"]
mod tests;
