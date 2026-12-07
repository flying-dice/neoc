//! Unit tests of `spawn.rs`: the shell `system` picks, what `run` and `system` make of a process's output, and the
//! failures only a substitute for the system can cause (a pipe that fails, a wait the system refuses).

use super::{crlf_to_lf, shell};

#[test]
fn crlf_becomes_lf_and_a_lone_cr_stays() {
    assert_eq!(crlf_to_lf(b"a\r\nb\rc\r"), b"a\nb\rc\r");
    assert_eq!(crlf_to_lf(b"\r\r\n"), b"\r\n");
}

/// The options' shell when it is not empty, else the variable's value when it fits Lute's 1024-byte buffer (1023
/// bytes and its NUL), else the fallback.
#[test]
fn the_shell_is_the_named_one_then_the_variables_then_the_fallback() {
    let fits = vec![b'/'; 1023];
    let too_long = vec![b'/'; 1024];
    assert_eq!(shell(Some(b"zsh"), Some(b"fish".to_vec()), "/bin/sh"), b"zsh");
    assert_eq!(shell(Some(b""), Some(b"fish".to_vec()), "/bin/sh"), b"fish");
    assert_eq!(shell(None, Some(b"fish".to_vec()), "/bin/sh"), b"fish");
    assert_eq!(shell(None, Some(fits.clone()), "/bin/sh"), fits);
    assert_eq!(shell(None, Some(too_long), "/bin/sh"), b"/bin/sh");
    assert_eq!(shell(None, None, "/bin/sh"), b"/bin/sh");
    // an empty variable is a value, as `uv_os_getenv` gives it, and the spawn refuses it
    assert_eq!(shell(None, Some(Vec::new()), "/bin/sh"), b"");
}

/// A pipe that answers each read from a list: an error, or bytes (none: closed). Its descriptor is a socket whose
/// other end is closed, so the wait for it (`poll`) always says it can be read.
#[cfg(unix)]
struct Scripted {
    reads: std::collections::VecDeque<std::io::Result<Vec<u8>>>,
    socket: std::os::unix::net::UnixStream,
}

#[cfg(unix)]
impl Scripted {
    fn new(reads: Vec<std::io::Result<Vec<u8>>>) -> Self {
        let (socket, other) = std::os::unix::net::UnixStream::pair().unwrap();
        drop(other);
        Self { reads: reads.into(), socket }
    }
}

#[cfg(unix)]
impl std::io::Read for Scripted {
    fn read(&mut self, chunk: &mut [u8]) -> std::io::Result<usize> {
        let bytes = self.reads.pop_front().unwrap_or_else(|| Ok(Vec::new()))?;
        chunk[..bytes.len()].copy_from_slice(&bytes);
        Ok(bytes.len())
    }
}

#[cfg(unix)]
impl std::os::fd::AsFd for Scripted {
    fn as_fd(&self) -> std::os::fd::BorrowedFd<'_> {
        self.socket.as_fd()
    }
}

/// What a reader of `pipe` holds once the pipe is done with.
#[cfg(unix)]
fn read_out(pipe: Scripted, stream: &str) -> neoc_vm_core::lute::LuteResult<Vec<u8>> {
    let (done, finished) = std::sync::mpsc::channel();
    let reader = super::Reader::start(pipe, done);
    finished.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    reader.take(stream)
}

/// A read a signal handler interrupted is tried again, and what came before and after it is kept.
#[cfg(unix)]
#[test]
fn an_interrupted_read_is_tried_again_and_loses_nothing() {
    let interrupted = || Err(std::io::ErrorKind::Interrupted.into());
    let pipe = Scripted::new(vec![Ok(b"one ".to_vec()), interrupted(), Ok(b"two".to_vec()), interrupted()]);
    assert_eq!(read_out(pipe, "stdout").ok().as_deref(), Some(&b"one two"[..]));
}

/// A pipe the system fails to read ends the call in Lute's words (`Process error: stdout read error: <libuv's text>`),
/// whatever was read before it.
#[cfg(unix)]
#[test]
fn a_failed_read_is_reported_in_lutes_words() {
    let io_error = || Err(std::io::Error::from_raw_os_error(rustix::io::Errno::IO.raw_os_error()));
    let pipe =
        Scripted::new(vec![Ok(b"partial".to_vec()), Err(std::io::ErrorKind::Interrupted.into()), io_error()]);
    let Err(neoc_vm_core::lute::LuteError::Plain(message)) = read_out(pipe, "stderr") else {
        panic!("the failure was not reported as a plain error");
    };
    assert_eq!(message, "Process error: stderr read error: i/o error");
}

/// A process that was started, as the wait and the kills share it.
#[cfg(unix)]
fn live(program: &str, args: &[&str]) -> super::Live {
    let child = std::process::Command::new(program).args(args).spawn().unwrap();
    super::Live { child: std::sync::Mutex::new(child) }
}

/// How many `waitid`s `until_ended` asks for before it returns, given their answers in turn (a call past the answers
/// fails the test).
#[cfg(unix)]
fn until_ended_with(answers: &[rustix::io::Result<()>]) -> usize {
    let mut calls = 0;
    super::until_ended(|| {
        calls += 1;
        answers[calls - 1]
    });
    calls
}

/// A `waitid` a signal handler interrupted is called again; one that says the process ended, that it was reaped
/// already, or that the system refuses the call (it cannot block) ends the wait in it.
#[cfg(unix)]
#[test]
fn an_interrupted_wait_is_tried_again() {
    use rustix::io::Errno;
    assert_eq!(until_ended_with(&[Err(Errno::INTR), Ok(())]), 2);
    assert_eq!(until_ended_with(&[Err(Errno::INTR), Err(Errno::CHILD)]), 2);
    assert_eq!(until_ended_with(&[Err(Errno::INTR), Err(Errno::PERM)]), 2);
    assert_eq!(until_ended_with(&[Err(Errno::NOSYS)]), 1);
}

/// The wait of a process blocks in `waitid` until it ended, and then reaps it: the result is how it ended.
#[cfg(unix)]
#[test]
fn the_wait_blocks_until_the_end_then_reaps() {
    let process = live("sh", &["-c", "sleep 0.1; exit 4"]);
    let pid = rustix::process::Pid::from_child(&super::lock(&process.child));
    assert_eq!(process.wait().unwrap().code(), Some(4));
    assert!(reaped(pid), "the process was left a zombie");
}

/// Whether the process `pid` was reaped: the system no longer knows it as a child of this program. A zombie (ended,
/// not reaped) or a process still running is still a child.
#[cfg(unix)]
fn reaped(pid: rustix::process::Pid) -> bool {
    use rustix::process::{WaitOptions, waitpid};
    matches!(waitpid(Some(pid), WaitOptions::NOHANG), Err(rustix::io::Errno::CHILD))
}

/// A `waitid` the system refuses (a sandbox's policy that allows the ordinary wait) does not fail the call: the wait
/// looks whether the process has ended, as it does where there is no `waitid`, and reaps it, so no zombie is left.
#[cfg(unix)]
#[test]
fn a_refused_wait_looks_for_the_end_instead_and_reaps_the_process() {
    let process = live("sh", &["-c", "sleep 0.2; exit 3"]);
    let pid = rustix::process::Pid::from_child(&super::lock(&process.child));
    let status = process.wait_until(|| super::until_ended(|| Err(rustix::io::Errno::PERM))).unwrap();
    assert_eq!(status.code(), Some(3));
    assert!(reaped(pid), "the process was left a zombie");
}

/// While the wait looks for the end of a process whose `waitid` was refused, it holds the lock only to look: a kill
/// gets through, and the wait then says the process was killed.
#[cfg(unix)]
#[test]
fn a_refused_wait_leaves_the_process_to_kill() {
    use std::os::unix::process::ExitStatusExt as _;
    let process = std::sync::Arc::new(live("sleep", &["30"]));
    let waiting = std::sync::Arc::clone(&process);
    let wait = std::thread::spawn(move || {
        waiting.wait_until(|| super::until_ended(|| Err(rustix::io::Errno::PERM)))
    });
    std::thread::sleep(std::time::Duration::from_millis(100));
    let started = std::time::Instant::now();
    process.kill();
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "the kill waited behind the wait");
    assert_eq!(wait.join().unwrap().unwrap().signal(), Some(9));
}

/// A process whose call ends before its wait (the call failed, or was abandoned) is killed and reaped: no zombie is
/// left behind for the rest of the run.
#[cfg(unix)]
#[test]
fn a_process_left_without_its_wait_is_killed_and_reaped() {
    let child = std::process::Command::new("sleep").arg("30").spawn().unwrap();
    let pid = rustix::process::Pid::from_child(&child);
    drop(super::Started::new(child, true));
    assert!(reaped(pid), "the process was left running or a zombie");
}

/// A process reaped behind the wait's back (as Linux reaps each child itself when `SIGCHLD` is ignored and nothing
/// handles it) leaves the reap nothing: the call fails in Lute's `Process error` words, with libuv's text, which has
/// no word for `ECHILD`.
#[cfg(unix)]
#[test]
fn a_process_reaped_behind_the_waits_back_fails_the_call() {
    let child = std::process::Command::new("true").spawn().unwrap();
    let pid = rustix::process::Pid::from_child(&child);
    let started = super::Started::new(child, true);
    rustix::process::waitpid(Some(pid), rustix::process::WaitOptions::empty()).unwrap();
    let Err(neoc_vm_core::lute::LuteError::Plain(message)) = started.finish() else {
        panic!("a reap that found nothing was not reported as a plain error");
    };
    assert_eq!(message, "Process error: unknown error");
}

/// A kill signals the process unless the look under the lock found it reaped, by the wait (a status) or, on Unix,
/// behind the wait's back (`ECHILD`), when its id may be another program's. A look the system refuses (from a sandbox
/// that refuses `wait4`) leaves a process that may still run and that nothing else can reap, so the kill signals it.
#[test]
fn a_kill_signals_unless_the_process_was_reaped() {
    let failed = |code: i32| Err(std::io::Error::from_raw_os_error(code));
    assert!(super::may_signal(&Ok(None)), "a process still running is signalled");
    let reaped = Ok(Some(std::process::ExitStatus::default()));
    assert!(!super::may_signal(&reaped), "a process the wait reaped is not signalled");
    let refused = 1; // `EPERM` on Unix
    assert!(super::may_signal(&failed(refused)), "a process whose look was refused is signalled");
    #[cfg(unix)]
    assert!(
        !super::may_signal(&failed(rustix::io::Errno::CHILD.raw_os_error())),
        "a process reaped behind the wait's back is not signalled"
    );
}

/// A process the wait reaped already (the drop of `Started` waits again after the call's own wait) gives the status
/// the wait kept, and the wait does not block again: by the process's id, it would be waiting for whatever child of
/// neoc was given that id since.
#[cfg(unix)]
#[test]
fn a_reaped_process_is_not_waited_for_again() {
    let process = live("true", &[]);
    assert!(process.wait().unwrap().success());
    let mut blocked = 0;
    let status = process.wait_until(|| blocked += 1).unwrap();
    assert!(status.success(), "the kept status was not given");
    assert_eq!(blocked, 0, "the wait blocked again for a process it had reaped");
}

/// The wait for a running process blocks before it looks again, so a look the system refuses (`wait4`, under a
/// sandbox that allows `waitid`) comes only once the process has ended, and the failed call leaves nothing running.
/// The process (`cat`) runs until the wait has begun to block: it reads its input, which the block closes first.
#[cfg(unix)]
#[test]
fn the_wait_blocks_before_it_looks() {
    use rustix::process::{Pid, WaitId, WaitIdOptions, waitid};
    let mut child = std::process::Command::new("cat")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take();
    let pid = Pid::from_child(&child);
    let process = super::Live { child: std::sync::Mutex::new(child) };
    let mut blocked = 0;
    let options = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT;
    let status = process
        .wait_until(|| {
            blocked += 1;
            drop(input.take());
            super::until_ended(|| waitid(WaitId::Pid(pid), options).map(drop));
        })
        .unwrap();
    assert!(status.success());
    assert_eq!(blocked, 1, "the wait looked again before it blocked");
}
