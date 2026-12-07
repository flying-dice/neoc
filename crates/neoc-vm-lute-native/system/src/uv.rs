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
