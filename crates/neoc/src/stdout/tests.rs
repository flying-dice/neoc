use std::process::{Command, Stdio};

/// Set in the child process of the test below.
const CHILD: &str = "NEOC_TEST_STDOUT_CHILD";

/// The child prints with Luau's own `print` and then aborts, which writes out nothing C still holds, so only a line
/// that had already left is there to read. A child, because C's `stdout` is the whole process's.
#[test]
fn a_printed_line_has_left_before_the_program_is_killed() {
    if std::env::var_os(CHILD).is_some() {
        super::write_each_line_at_once();
        mlua::Lua::new().load("print('kept', 1)").exec().unwrap();
        std::process::abort();
    }
    let child = Command::new(std::env::current_exe().unwrap())
        .args([
            "stdout::tests::a_printed_line_has_left_before_the_program_is_killed",
            "--exact",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .stderr(Stdio::null())
        .output()
        .unwrap();
    assert!(!child.status.success(), "the child was to abort");
    let printed = String::from_utf8_lossy(&child.stdout);
    assert!(printed.contains("kept\t1"), "{printed:?}");
}
