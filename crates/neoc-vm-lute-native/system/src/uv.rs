//! libuv's text for a system error (`uv_strerror`), as Lute's `luaL_error` words a failed call into the system.

/// libuv's text for each POSIX error number of `UV_ERRNO_MAP` (`include/uv.h`) that has a name on Unix. The calls this
/// module makes (`gethostname`, `sysctl`) meet only a few, but a failure keeps libuv's text for whichever it is. A
/// table, not a `match`: it is data, read by one lookup.
const UV_TEXT: &[(rustix::io::Errno, &str)] = {
    use rustix::io::Errno;
    &[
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
        (Errno::TOOBIG, "argument list too long"),
        (Errno::ADDRINUSE, "address already in use"),
        (Errno::ADDRNOTAVAIL, "address not available"),
        (Errno::AFNOSUPPORT, "address family not supported"),
        (Errno::AGAIN, "resource temporarily unavailable"),
        (Errno::ALREADY, "connection already in progress"),
        (Errno::BADF, "bad file descriptor"),
        (Errno::BUSY, "resource busy or locked"),
        (Errno::CANCELED, "operation canceled"),
        (Errno::CONNABORTED, "software caused connection abort"),
        (Errno::CONNREFUSED, "connection refused"),
        (Errno::CONNRESET, "connection reset by peer"),
        (Errno::DESTADDRREQ, "destination address required"),
        (Errno::EXIST, "file already exists"),
        (Errno::FBIG, "file too large"),
        (Errno::HOSTUNREACH, "host is unreachable"),
        (Errno::ISCONN, "socket is already connected"),
        (Errno::ISDIR, "illegal operation on a directory"),
        (Errno::LOOP, "too many symbolic links encountered"),
        (Errno::MFILE, "too many open files"),
        (Errno::MSGSIZE, "message too long"),
        (Errno::NETDOWN, "network is down"),
        (Errno::NETUNREACH, "network is unreachable"),
        (Errno::NFILE, "file table overflow"),
        (Errno::NOBUFS, "no buffer space available"),
        (Errno::NODEV, "no such device"),
        (Errno::NOPROTOOPT, "protocol not available"),
        (Errno::NOSPC, "no space left on device"),
        (Errno::NOTCONN, "socket is not connected"),
        (Errno::NOTDIR, "not a directory"),
        (Errno::NOTEMPTY, "directory not empty"),
        (Errno::NOTSOCK, "socket operation on non-socket"),
        (Errno::NOTSUP, "operation not supported on socket"),
        (Errno::OVERFLOW, "value too large for defined data type"),
        (Errno::PIPE, "broken pipe"),
        (Errno::PROTO, "protocol error"),
        (Errno::PROTONOSUPPORT, "protocol not supported"),
        (Errno::PROTOTYPE, "protocol wrong type for socket"),
        (Errno::RANGE, "result too large"),
        (Errno::ROFS, "read-only file system"),
        (Errno::SHUTDOWN, "cannot send after transport endpoint shutdown"),
        (Errno::SPIPE, "invalid seek"),
        (Errno::SRCH, "no such process"),
        (Errno::TIMEDOUT, "connection timed out"),
        (Errno::TXTBSY, "text file is busy"),
        (Errno::XDEV, "cross-device link not permitted"),
        (Errno::NXIO, "no such device or address"),
        (Errno::MLINK, "too many links"),
        (Errno::NOTTY, "inappropriate ioctl for device"),
        (Errno::ILSEQ, "illegal byte sequence"),
        (Errno::HOSTDOWN, "host is down"),
        (Errno::NOEXEC, "exec format error"),
        (Errno::SOCKTNOSUPPORT, "socket type not supported"),
    ]
};

/// The errors libuv names that only some Unix systems define: Linux's, and macOS's and the BSDs'.
#[cfg(target_os = "linux")]
const UV_TEXT_HERE: &[(rustix::io::Errno, &str)] = {
    use rustix::io::Errno;
    &[
        (Errno::NONET, "machine is not on the network"),
        (Errno::REMOTEIO, "remote I/O error"),
        (Errno::NODATA, "no data available"),
        (Errno::UNATCH, "protocol driver not attached"),
    ]
};

/// The errors libuv names that only some Unix systems define: Linux's, and macOS's and the BSDs'.
#[cfg(target_vendor = "apple")]
const UV_TEXT_HERE: &[(rustix::io::Errno, &str)] = {
    use rustix::io::Errno;
    &[(Errno::FTYPE, "inappropriate file type or format"), (Errno::NODATA, "no data available")]
};

/// No system-specific names elsewhere.
#[cfg(not(any(target_os = "linux", target_vendor = "apple")))]
const UV_TEXT_HERE: &[(rustix::io::Errno, &str)] = &[];

/// libuv's text for the error number `errno`: `Unknown system error <code>` for one it has no name for, as
/// `uv_strerror` words it, where `<code>` is libuv's own (negative) error code, `-errno`.
pub fn strerror(errno: i32) -> String {
    let key = rustix::io::Errno::from_raw_os_error(errno);
    let named = UV_TEXT.iter().chain(UV_TEXT_HERE).find(|(code, _)| *code == key);
    let Some((_, text)) = named else {
        // coverage-unit-only: the calls this module makes fail with errors libuv names (a sandbox's `EPERM`); only a
        // seccomp filter returning a number libuv has no name for (say `ECHILD` from `uname`) reaches this, and the
        // features run under no such filter. Unit test:
        // `uv::tests::an_error_number_libuv_has_no_name_for_is_unknown_system_error_n`
        return format!("Unknown system error {}", -i64::from(errno));
    };
    (*text).to_owned()
}

#[cfg(test)]
#[path = "uv_tests.rs"]
mod tests;
