//! Unit tests of `spawn.rs`: what `run` and `system` make of a process's output.

use super::crlf_to_lf;

#[test]
fn crlf_becomes_lf_and_a_lone_cr_stays() {
    assert_eq!(crlf_to_lf(b"a\r\nb\rc\r"), b"a\nb\rc\r");
    assert_eq!(crlf_to_lf(b"\r\r\n"), b"\r\n");
}
