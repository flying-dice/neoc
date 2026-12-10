//! What the integration tests share: answering neoc's permission prompt at a terminal.

// clippy's allow-*-in-tests covers #[test] functions only; this file's helpers are test code too, where a failed
// step should fail the test
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{ErrorKind, Read as _, Seek as _, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_neoc");

/// Runs `neoc args` in `dir` under a pseudo-terminal (`script`), types `answer` at its first prompt, and returns what
/// it showed. `None` when `script` is not on this machine.
pub fn answer_prompt(
    dir: &Path,
    args: &[&str],
    env: &[(&str, &str)],
    answer: &str,
) -> Option<String> {
    let mut command = Command::new("script");
    if cfg!(target_os = "linux") {
        // util-linux passes -c to the shell and -e returns the command's exit status.
        let words = std::iter::once(BIN)
            .chain(args.iter().copied())
            .map(|arg| format!("'{}'", arg.replace('\'', "'\\''")))
            .collect::<Vec<_>>();
        command.env("SHELL", "/bin/sh").args([
            "-q",
            "-e",
            "-c",
            &format!("exec {}", words.join(" ")),
            "/dev/null",
        ]);
    } else {
        command.args(["-q", "/dev/null", BIN]).args(args);
    }
    // A file lets us poll the process deadline without a full output pipe blocking the child.
    let mut transcript = tempfile::tempfile().unwrap();
    let mut child = match command
        .envs(env.iter().copied())
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(transcript.try_clone().unwrap())
        .stderr(transcript.try_clone().unwrap())
        .spawn()
    {
        Ok(child) => child,
        Err(err) if err.kind() == ErrorKind::NotFound => return None,
        Err(err) => panic!("could not start script: {err}"),
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    std::thread::sleep(Duration::from_millis(1500));
    // Keep the terminal input open until neoc has consumed the answer and exited.
    let sent = writeln!(child.stdin.as_mut().unwrap(), "{answer}");
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            break None;
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    transcript.rewind().unwrap();
    let mut bytes = Vec::new();
    transcript.read_to_end(&mut bytes).unwrap();
    let output = String::from_utf8_lossy(&bytes);
    let status = status.unwrap_or_else(|| panic!("terminal prompt timed out: {args:?}\n{output}"));
    assert!(
        status.success(),
        "terminal prompt exited with {status}: {args:?}\n{output}"
    );
    sent.unwrap_or_else(|err| panic!("could not answer the terminal prompt: {err}\n{output}"));
    Some(output.into_owned())
}
