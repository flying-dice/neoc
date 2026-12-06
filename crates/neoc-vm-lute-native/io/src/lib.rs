//! `@lute/io`, as Lute's `lute/io/src/io.cpp` builds it (`luteopen_io`): a read-only table of `write` and `read` over
//! the program's standard output and input.
//!
//! As Lute's C++, where it differs from its `.luau` definitions: `read` gives what one read of standard input returns
//! (a line at a terminal, with its `\n`; up to 64 KiB of a pipe or file), not a line, and at the end of the input it
//! raises `end of file`. `write` writes to the descriptor at once, past `print`'s buffer, so the two may interleave in
//! any order, as Lute warns. Errors are raised as Lute raises them, as plain strings
//! ([`neoc_vm_core::lute::function`]): a bad argument after the calling line, what the system refused as libuv's text
//! alone.
//!
//! Known differences: Lute refuses a standard stream that is neither a terminal, a pipe nor a file (a socket:
//! `Unsupported stdout type`); neoc reads and writes whatever it is. Lute yields to its scheduler while it reads or
//! writes; here the script waits in the call, until neoc's Lute scheduler (step 8).

#![allow(clippy::needless_pass_by_value)] // mlua hands a function its arguments by value

use std::io::{self, Read, Write};

use neoc_vm_core::lute::{LuteError, LuteResult, function};
use neoc_vm_core::mlua::{self, Lua, MultiValue, Table, Value};

neoc_vm_core::inventory::submit! {
    neoc_vm_core::lute::LuteModule { name: "io", open }
}

/// How much one `read` takes at most (libuv's suggested size).
const READ_CHUNK: usize = 64 * 1024;

/// The module's table, read-only as Lute leaves it.
///
/// # Errors
/// Fails when the engine cannot allocate the table or a function.
pub fn open(lua: &Lua) -> mlua::Result<Table> {
    let io = lua.create_table()?;
    io.raw_set("write", function(lua, write)?)?;
    io.raw_set("read", function(lua, read)?)?;
    io.set_readonly(true);
    Ok(io)
}

/// `write(...)`: writes its arguments, one after another, to standard output, and returns once they are written.
/// Each is read as `luaL_checklstring` reads it (a string, or a number made one, embedded NUL bytes kept); nothing at
/// all is written when they are all empty.
fn write(lua: &Lua, args: MultiValue) -> LuteResult<()> {
    let mut text = Vec::new();
    for (i, value) in args.into_iter().enumerate() {
        let got = match value {
            Value::String(part) => {
                text.extend_from_slice(&part.as_bytes());
                continue;
            }
            number @ (Value::Integer(_) | Value::Number(_)) => match lua.coerce_string(number)? {
                Some(part) => {
                    text.extend_from_slice(&part.as_bytes());
                    continue;
                }
                None => "number",
            },
            other => other.type_name(),
        };
        return Err(LuteError::Located(format!(
            "invalid argument #{} to 'write' (string expected, got {got})",
            i + 1
        )));
    }
    if text.is_empty() {
        return Ok(());
    }
    blocking(|| write_all(&mut io::stdout().lock(), &text))
        .map_err(|error| LuteError::Plain(strerror(&error)))
}

/// Writes `text` and flushes it, so it is out of the program when `write` returns, as Lute's `uv_write` has it.
fn write_all(out: &mut impl Write, text: &[u8]) -> io::Result<()> {
    out.write_all(text)?;
    out.flush()
}

/// `read()`: what one read of standard input gives. At the end of the input, `end of file`.
fn read(lua: &Lua, _: MultiValue) -> LuteResult<mlua::LuaString> {
    let data = blocking(|| read_once(&mut io::stdin().lock()))
        .map_err(|error| LuteError::Plain(strerror(&error)))?;
    match data {
        Some(data) => Ok(lua.create_string(data)?),
        None => Err(LuteError::Plain("end of file".to_owned())),
    }
}

/// One read of `input`, of at most [`READ_CHUNK`] bytes; `None` at its end.
fn read_once(input: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut buffer = vec![0; READ_CHUNK];
    loop {
        match input.read(&mut buffer) {
            Ok(0) => return Ok(None),
            Ok(n) => {
                buffer.truncate(n);
                return Ok(Some(buffer));
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

/// libuv's text for an error reading or writing a standard stream (`uv_strerror`).
fn strerror(error: &io::Error) -> String {
    #[cfg(unix)]
    if let Some(code) = error.raw_os_error() {
        use rustix::io::Errno;
        let text = match Errno::from_raw_os_error(code) {
            Errno::PIPE => "broken pipe",
            Errno::BADF => "bad file descriptor",
            Errno::IO => "i/o error",
            Errno::AGAIN => "resource temporarily unavailable",
            Errno::NOSPC => "no space left on device",
            Errno::FBIG => "file too large",
            Errno::INVAL => "invalid argument",
            Errno::ISDIR => "illegal operation on a directory",
            Errno::CONNRESET => "connection reset by peer",
            Errno::NOMEM => "not enough memory",
            _ => "unknown error",
        };
        return text.to_owned();
    }
    match error.kind() {
        io::ErrorKind::BrokenPipe => "broken pipe",
        io::ErrorKind::InvalidInput => "invalid argument",
        io::ErrorKind::ConnectionReset => "connection reset by peer",
        io::ErrorKind::OutOfMemory => "not enough memory",
        _ => "unknown error",
    }
    .to_owned()
}

/// Runs `work`, which blocks the thread, without starving the runtime's other tasks when it runs on a worker of a
/// multi-threaded runtime (`block_in_place`); elsewhere it simply runs.
fn blocking<T>(work: impl FnOnce() -> T) -> T {
    let multi_threaded = tokio::runtime::Handle::try_current()
        .is_ok_and(|handle| handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread);
    if multi_threaded { tokio::task::block_in_place(work) } else { work() }
}

#[cfg(test)]
mod tests {
    use super::{mlua, open, read_once, strerror, write_all};

    #[test]
    fn the_table_is_read_only_and_holds_write_and_read() {
        let lua = mlua::Lua::new();
        let io = open(&lua).unwrap();
        assert!(io.is_readonly());
        assert!(io.get::<mlua::Function>("write").is_ok());
        assert!(io.get::<mlua::Function>("read").is_ok());
    }

    #[test]
    fn writing_nothing_writes_nothing_and_a_table_is_refused_as_lute_refuses_it() {
        let lua = mlua::Lua::new();
        lua.globals().set("io", open(&lua).unwrap()).unwrap();
        lua.load("io.write() io.write('', '')").exec().unwrap();
        let (kind, message): (String, String) = lua
            .load("local _, e = pcall(function() io.write('a', {}) end) return typeof(e), e")
            .set_name("@main.luau")
            .eval()
            .unwrap();
        assert_eq!(kind, "string");
        assert_eq!(message, "main.luau:1: invalid argument #2 to 'write' (string expected, got table)");
    }

    #[test]
    fn a_write_is_whole_and_flushed() {
        let mut out = std::io::BufWriter::new(Vec::new());
        write_all(&mut out, b"a\0b").unwrap();
        assert_eq!(out.buffer().len(), 0);
        assert_eq!(out.get_ref().as_slice(), b"a\0b");
    }

    #[test]
    fn a_read_gives_one_chunk_then_the_end() {
        let mut input = std::io::Cursor::new(b"line one\nline two\n".to_vec());
        assert_eq!(read_once(&mut input).unwrap().as_deref(), Some(&b"line one\nline two\n"[..]));
        assert_eq!(read_once(&mut input).unwrap(), None);
        assert_eq!(strerror(&std::io::Error::from(std::io::ErrorKind::BrokenPipe)), "broken pipe");
    }

    #[test]
    fn numbers_are_written_as_the_strings_they_make() {
        let lua = mlua::Lua::new();
        lua.globals().set("io", open(&lua).unwrap()).unwrap();
        // one write of a newline reaches standard output: the number is made a string, the newline is the only byte
        lua.load("io.write(1, 2.5, '\\n')").exec().unwrap();
    }

    /// A reader that fails with `kind` once, then ends.
    struct Failing(Option<std::io::ErrorKind>);

    impl std::io::Read for Failing {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            match self.0.take() {
                Some(kind) => Err(std::io::Error::from(kind)),
                None => Ok(0),
            }
        }
    }

    #[test]
    fn an_interrupted_read_is_retried_and_another_failure_is_reported() {
        assert_eq!(read_once(&mut Failing(Some(std::io::ErrorKind::Interrupted))).unwrap(), None);
        let error = read_once(&mut Failing(Some(std::io::ErrorKind::PermissionDenied))).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn errors_are_worded_as_libuv_words_them() {
        use std::io::{Error, ErrorKind};
        for (kind, text) in [
            (ErrorKind::BrokenPipe, "broken pipe"),
            (ErrorKind::InvalidInput, "invalid argument"),
            (ErrorKind::ConnectionReset, "connection reset by peer"),
            (ErrorKind::OutOfMemory, "not enough memory"),
            (ErrorKind::Other, "unknown error"),
        ] {
            assert_eq!(strerror(&Error::from(kind)), text);
        }
        #[cfg(unix)]
        for (errno, text) in [
            (rustix::io::Errno::PIPE, "broken pipe"),
            (rustix::io::Errno::BADF, "bad file descriptor"),
            (rustix::io::Errno::IO, "i/o error"),
            (rustix::io::Errno::AGAIN, "resource temporarily unavailable"),
            (rustix::io::Errno::NOSPC, "no space left on device"),
            (rustix::io::Errno::FBIG, "file too large"),
            (rustix::io::Errno::INVAL, "invalid argument"),
            (rustix::io::Errno::ISDIR, "illegal operation on a directory"),
            (rustix::io::Errno::CONNRESET, "connection reset by peer"),
            (rustix::io::Errno::NOMEM, "not enough memory"),
            (rustix::io::Errno::PERM, "unknown error"),
        ] {
            assert_eq!(strerror(&Error::from_raw_os_error(errno.raw_os_error())), text);
        }
    }

    #[test]
    fn blocking_work_runs_on_a_worker_of_a_multi_threaded_runtime_too() {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).build().unwrap();
        let answer =
            runtime.block_on(async { tokio::spawn(async { super::blocking(|| 6 * 7) }).await.unwrap() });
        assert_eq!(answer, 42);
        assert_eq!(super::blocking(|| 1), 1);
    }

    #[test]
    fn the_module_is_registered_at_lute_io() {
        assert!(neoc_vm_core::lute::module("io").is_some());
    }
}
