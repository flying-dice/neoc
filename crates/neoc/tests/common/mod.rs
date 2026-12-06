//! What the integration tests share: answering neoc's permission prompt at a terminal.

// clippy's allow-*-in-tests covers #[test] functions only; this file's helpers are test code too, where a failed
// step should fail the test
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_neoc");

/// Runs `neoc args` in `dir` under a pseudo-terminal (`script`), types `answer` at its first prompt, and returns what
/// it showed. `None` when `script` is not on this machine.
pub fn answer_prompt(
    dir: &Path,
    args: &[&str],
    env: &[(&str, &str)],
    answer: &str,
) -> Option<String> {
    let out = Command::new("script")
        .args(["-q", "/dev/null", BIN])
        .args(args)
        .envs(env.iter().copied())
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            std::thread::sleep(std::time::Duration::from_millis(1500));
            let mut stdin = child.stdin.take().unwrap();
            stdin.write_all(format!("{answer}\n").as_bytes())?;
            // `script` ends the session when its input ends: keep it open until the run is over
            let out = child.wait_with_output();
            drop(stdin);
            out
        })
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}
