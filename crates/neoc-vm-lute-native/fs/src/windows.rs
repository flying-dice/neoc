//! libuv's wording of the system's codes on Windows, as libuv 1.50 (the version Lute pins, `extern/libuv.tune`) makes
//! them: `uv_translate_sys_error` (`src/win/error.c:66`) turns a Windows code into a libuv code, whose text is
//! `uv_strerror`'s (`include/uv.h`, `UV_ERRNO_MAP`). It is data over numbers, so it is built and tested on every
//! system; only Windows uses it.

use super::Transfer;

/// `ERROR_ACCESS_DENIED`.
const ACCESS_DENIED: i32 = 5;
/// `ERROR_INVALID_FLAGS`.
const INVALID_FLAGS: i32 = 1004;
/// `ERROR_BROKEN_PIPE` and `ERROR_NO_DATA`: a pipe whose reader has gone, which a write takes as `UV_EPIPE`
/// (`uv_translate_write_sys_error`, `src/win/error.c:176`).
const WRITE_BROKEN_PIPE: [i32; 2] = [109, 232];

/// `uv_translate_sys_error`'s cases, in its order: a Windows code (`ERROR_*` from `winerror.h`, `WSA*` from
/// `winsock2.h`) and the text of the libuv code it becomes.
const TRANSLATED: [(i32, &str); 100] = [
    (10013, "permission denied"),                   // WSAEACCES: UV_EACCES
    (740, "permission denied"),                     // ERROR_ELEVATION_REQUIRED: UV_EACCES
    (1920, "permission denied"),                    // ERROR_CANT_ACCESS_FILE: UV_EACCES
    (1227, "address already in use"),               // ERROR_ADDRESS_ALREADY_ASSOCIATED: UV_EADDRINUSE
    (10048, "address already in use"),              // WSAEADDRINUSE: UV_EADDRINUSE
    (10049, "address not available"),               // WSAEADDRNOTAVAIL: UV_EADDRNOTAVAIL
    (10047, "address family not supported"),        // WSAEAFNOSUPPORT: UV_EAFNOSUPPORT
    (10035, "resource temporarily unavailable"),    // WSAEWOULDBLOCK: UV_EAGAIN
    (232, "resource temporarily unavailable"),      // ERROR_NO_DATA: UV_EAGAIN
    (10037, "connection already in progress"),      // WSAEALREADY: UV_EALREADY
    (1004, "bad file descriptor"),                  // ERROR_INVALID_FLAGS: UV_EBADF
    (6, "bad file descriptor"),                     // ERROR_INVALID_HANDLE: UV_EBADF
    (33, "resource busy or locked"),                // ERROR_LOCK_VIOLATION: UV_EBUSY
    (231, "resource busy or locked"),               // ERROR_PIPE_BUSY: UV_EBUSY
    (32, "resource busy or locked"),                // ERROR_SHARING_VIOLATION: UV_EBUSY
    (995, "operation canceled"),                    // ERROR_OPERATION_ABORTED: UV_ECANCELED
    (10004, "operation canceled"),                  // WSAEINTR: UV_ECANCELED
    (1113, "invalid Unicode character"),            // ERROR_NO_UNICODE_TRANSLATION: UV_ECHARSET
    (1236, "software caused connection abort"),     // ERROR_CONNECTION_ABORTED: UV_ECONNABORTED
    (10053, "software caused connection abort"),    // WSAECONNABORTED: UV_ECONNABORTED
    (1225, "connection refused"),                   // ERROR_CONNECTION_REFUSED: UV_ECONNREFUSED
    (10061, "connection refused"),                  // WSAECONNREFUSED: UV_ECONNREFUSED
    (64, "connection reset by peer"),               // ERROR_NETNAME_DELETED: UV_ECONNRESET
    (10054, "connection reset by peer"),            // WSAECONNRESET: UV_ECONNRESET
    (183, "file already exists"),                   // ERROR_ALREADY_EXISTS: UV_EEXIST
    (80, "file already exists"),                    // ERROR_FILE_EXISTS: UV_EEXIST
    (998, "bad address in system call argument"),   // ERROR_NOACCESS: UV_EFAULT
    (10014, "bad address in system call argument"), // WSAEFAULT: UV_EFAULT
    (1232, "host is unreachable"),                  // ERROR_HOST_UNREACHABLE: UV_EHOSTUNREACH
    (10065, "host is unreachable"),                 // WSAEHOSTUNREACH: UV_EHOSTUNREACH
    (122, "invalid argument"),                      // ERROR_INSUFFICIENT_BUFFER: UV_EINVAL
    (13, "invalid argument"),                       // ERROR_INVALID_DATA: UV_EINVAL
    (87, "invalid argument"),                       // ERROR_INVALID_PARAMETER: UV_EINVAL
    (1464, "invalid argument"),                     // ERROR_SYMLINK_NOT_SUPPORTED: UV_EINVAL
    (10022, "invalid argument"),                    // WSAEINVAL: UV_EINVAL
    (10046, "invalid argument"),                    // WSAEPFNOSUPPORT: UV_EINVAL
    (1102, "i/o error"),                            // ERROR_BEGINNING_OF_MEDIA: UV_EIO
    (1111, "i/o error"),                            // ERROR_BUS_RESET: UV_EIO
    (23, "i/o error"),                              // ERROR_CRC: UV_EIO
    (1166, "i/o error"),                            // ERROR_DEVICE_DOOR_OPEN: UV_EIO
    (1165, "i/o error"),                            // ERROR_DEVICE_REQUIRES_CLEANING: UV_EIO
    (1393, "i/o error"),                            // ERROR_DISK_CORRUPT: UV_EIO
    (1129, "i/o error"),                            // ERROR_EOM_OVERFLOW: UV_EIO
    (1101, "i/o error"),                            // ERROR_FILEMARK_DETECTED: UV_EIO
    (31, "i/o error"),                              // ERROR_GEN_FAILURE: UV_EIO
    (1106, "i/o error"),                            // ERROR_INVALID_BLOCK_LENGTH: UV_EIO
    (1117, "i/o error"),                            // ERROR_IO_DEVICE: UV_EIO
    (1104, "i/o error"),                            // ERROR_NO_DATA_DETECTED: UV_EIO
    (205, "i/o error"),                             // ERROR_NO_SIGNAL_SENT: UV_EIO
    (110, "i/o error"),                             // ERROR_OPEN_FAILED: UV_EIO
    (1103, "i/o error"),                            // ERROR_SETMARK_DETECTED: UV_EIO
    (156, "i/o error"),                             // ERROR_SIGNAL_REFUSED: UV_EIO
    (10056, "socket is already connected"),         // WSAEISCONN: UV_EISCONN
    (1921, "too many symbolic links encountered"),  // ERROR_CANT_RESOLVE_FILENAME: UV_ELOOP
    (4, "too many open files"),                     // ERROR_TOO_MANY_OPEN_FILES: UV_EMFILE
    (10024, "too many open files"),                 // WSAEMFILE: UV_EMFILE
    (10040, "message too long"),                    // WSAEMSGSIZE: UV_EMSGSIZE
    (111, "name too long"),                         // ERROR_BUFFER_OVERFLOW: UV_ENAMETOOLONG
    (206, "name too long"),                         // ERROR_FILENAME_EXCED_RANGE: UV_ENAMETOOLONG
    (1231, "network is unreachable"),               // ERROR_NETWORK_UNREACHABLE: UV_ENETUNREACH
    (10051, "network is unreachable"),              // WSAENETUNREACH: UV_ENETUNREACH
    (10055, "no buffer space available"),           // WSAENOBUFS: UV_ENOBUFS
    (161, "no such file or directory"),             // ERROR_BAD_PATHNAME: UV_ENOENT
    (267, "no such file or directory"),             // ERROR_DIRECTORY: UV_ENOENT
    (203, "no such file or directory"),             // ERROR_ENVVAR_NOT_FOUND: UV_ENOENT
    (2, "no such file or directory"),               // ERROR_FILE_NOT_FOUND: UV_ENOENT
    (123, "no such file or directory"),             // ERROR_INVALID_NAME: UV_ENOENT
    (15, "no such file or directory"),              // ERROR_INVALID_DRIVE: UV_ENOENT
    (4392, "no such file or directory"),            // ERROR_INVALID_REPARSE_DATA: UV_ENOENT
    (126, "no such file or directory"),             // ERROR_MOD_NOT_FOUND: UV_ENOENT
    (3, "no such file or directory"),               // ERROR_PATH_NOT_FOUND: UV_ENOENT
    (11001, "no such file or directory"),           // WSAHOST_NOT_FOUND: UV_ENOENT
    (11004, "no such file or directory"),           // WSANO_DATA: UV_ENOENT
    (8, "not enough memory"),                       // ERROR_NOT_ENOUGH_MEMORY: UV_ENOMEM
    (14, "not enough memory"),                      // ERROR_OUTOFMEMORY: UV_ENOMEM
    (82, "no space left on device"),                // ERROR_CANNOT_MAKE: UV_ENOSPC
    (112, "no space left on device"),               // ERROR_DISK_FULL: UV_ENOSPC
    (277, "no space left on device"),               // ERROR_EA_TABLE_FULL: UV_ENOSPC
    (1100, "no space left on device"),              // ERROR_END_OF_MEDIA: UV_ENOSPC
    (39, "no space left on device"),                // ERROR_HANDLE_DISK_FULL: UV_ENOSPC
    (2250, "socket is not connected"),              // ERROR_NOT_CONNECTED: UV_ENOTCONN
    (10057, "socket is not connected"),             // WSAENOTCONN: UV_ENOTCONN
    (145, "directory not empty"),                   // ERROR_DIR_NOT_EMPTY: UV_ENOTEMPTY
    (10038, "socket operation on non-socket"),      // WSAENOTSOCK: UV_ENOTSOCK
    (50, "operation not supported on socket"),      // ERROR_NOT_SUPPORTED: UV_ENOTSUP
    (109, "end of file"),                           // ERROR_BROKEN_PIPE: UV_EOF
    (5, "operation not permitted"),                 // ERROR_ACCESS_DENIED: UV_EPERM
    (1314, "operation not permitted"),              // ERROR_PRIVILEGE_NOT_HELD: UV_EPERM
    (230, "broken pipe"),                           // ERROR_BAD_PIPE: UV_EPIPE
    (233, "broken pipe"),                           // ERROR_PIPE_NOT_CONNECTED: UV_EPIPE
    (10058, "broken pipe"),                         // WSAESHUTDOWN: UV_EPIPE
    (10043, "protocol not supported"),              // WSAEPROTONOSUPPORT: UV_EPROTONOSUPPORT
    (19, "read-only file system"),                  // ERROR_WRITE_PROTECT: UV_EROFS
    (121, "connection timed out"),                  // ERROR_SEM_TIMEOUT: UV_ETIMEDOUT
    (10060, "connection timed out"),                // WSAETIMEDOUT: UV_ETIMEDOUT
    (17, "cross-device link not permitted"),        // ERROR_NOT_SAME_DEVICE: UV_EXDEV
    (1, "illegal operation on a directory"),        // ERROR_INVALID_FUNCTION: UV_EISDIR
    (208, "argument list too long"),                // ERROR_META_EXPANSION_TOO_LONG: UV_E2BIG
    (10044, "socket type not supported"),           // WSAESOCKTNOSUPPORT: UV_ESOCKTNOSUPPORT
    (193, "inappropriate file type or format"),     // ERROR_BAD_EXE_FORMAT: UV_EFTYPE
];

/// libuv's text for a Windows code: its translation's, `unknown error` for a code it does not translate.
pub(super) fn text(code: i32) -> &'static str {
    TRANSLATED.iter().find(|(known, _)| *known == code).map_or("unknown error", |(_, text)| text)
}

/// libuv's text for a Windows code a read or write of a handle failed with. Windows refuses a handle opened without
/// the access with `ERROR_ACCESS_DENIED`, which `fs__read` and `fs__write` both take as `ERROR_INVALID_FLAGS`
/// (`src/win/fs.c:884` and `:1090`), a bad file descriptor (`src/win/error.c:82`), as Unix's `read` and `write` say
/// it. A write translates by `uv_translate_write_sys_error` (`src/win/fs.c:1094`). A read's end of a pipe is the end
/// of the file, not an error, in libuv (`src/win/fs.c:888`) and in std alike.
pub(super) fn transfer_text(code: i32, transfer: Transfer) -> &'static str {
    let code = if code == ACCESS_DENIED { INVALID_FLAGS } else { code };
    match transfer {
        Transfer::Write if WRITE_BROKEN_PIPE.contains(&code) => "broken pipe",
        Transfer::Read | Transfer::Write => text(code),
    }
}

#[cfg(test)]
mod tests {
    use super::{TRANSLATED, Transfer, text, transfer_text};

    /// Each code is translated once, as a `switch` has each case once.
    #[test]
    fn each_code_has_one_translation() {
        let mut codes: Vec<i32> = TRANSLATED.iter().map(|(code, _)| *code).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), TRANSLATED.len());
    }

    /// What the file calls meet, worded as libuv words it on Windows: a refusal is `EPERM`, not `EACCES`; a path
    /// under a file, and a name the system refuses, is no such entry.
    #[test]
    fn the_codes_files_meet_are_worded_as_libuv_words_them() {
        for (code, words) in [
            (5, "operation not permitted"),          // ERROR_ACCESS_DENIED
            (1314, "operation not permitted"),       // ERROR_PRIVILEGE_NOT_HELD
            (2, "no such file or directory"),        // ERROR_FILE_NOT_FOUND
            (3, "no such file or directory"),        // ERROR_PATH_NOT_FOUND
            (123, "no such file or directory"),      // ERROR_INVALID_NAME
            (267, "no such file or directory"),      // ERROR_DIRECTORY
            (80, "file already exists"),             // ERROR_FILE_EXISTS
            (183, "file already exists"),            // ERROR_ALREADY_EXISTS
            (145, "directory not empty"),            // ERROR_DIR_NOT_EMPTY
            (32, "resource busy or locked"),         // ERROR_SHARING_VIOLATION
            (6, "bad file descriptor"),              // ERROR_INVALID_HANDLE
            (1, "illegal operation on a directory"), // ERROR_INVALID_FUNCTION
            (109, "end of file"),                    // ERROR_BROKEN_PIPE
            (10054, "connection reset by peer"),     // WSAECONNRESET
            (9999, "unknown error"),
        ] {
            assert_eq!(text(code), words, "{code}");
        }
    }

    /// A handle opened without the access refuses a read or a write as a bad file descriptor; a write to a pipe whose
    /// reader has gone is a broken pipe; anything else is worded as any call's.
    #[test]
    fn a_read_or_write_is_worded_as_libuvs_fs_read_and_fs_write_word_it() {
        for (code, transfer, words) in [
            (5, Transfer::Read, "bad file descriptor"),
            (5, Transfer::Write, "bad file descriptor"),
            (109, Transfer::Write, "broken pipe"),
            (232, Transfer::Write, "broken pipe"),
            (232, Transfer::Read, "resource temporarily unavailable"),
            (112, Transfer::Write, "no space left on device"),
        ] {
            assert_eq!(transfer_text(code, transfer), words, "{code}");
        }
    }
}
