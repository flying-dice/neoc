//! Unit tests of `env.rs`: the record of the script's changes to the environment.

use super::{all, get, set};
use crate::tests::{in_a_child, in_the_child, this_binary};

#[test]
fn a_change_is_read_walked_and_undone() {
    let name = b"NEOC_LUTE_PROCESS_ENV_TEST".to_vec();
    assert_eq!(get(&name), None);
    set(name.clone(), Some(b"one".to_vec())).unwrap();
    assert_eq!(get(&name).as_deref(), Some(&b"one"[..]));
    assert!(all().iter().any(|(key, value)| *key == name && value == b"one"));
    set(name.clone(), None).unwrap();
    assert_eq!(get(&name), None);
    assert!(!all().iter().any(|(key, _)| *key == name));
}

/// The variable [`inherited_child`] is started with.
const INHERITED: &str = "NEOC_LUTE_PROCESS_INHERITED";

/// In a child started with [`INHERITED`] set: the variable is replaced in its place in the walk, then removed from it.
#[test]
#[ignore = "run in a child process by a_change_to_an_inherited_variable_replaces_it_in_the_walk"]
fn inherited_child() {
    if !in_the_child() {
        return;
    }
    let name = INHERITED.as_bytes().to_vec();
    assert_eq!(get(&name).as_deref(), Some(&b"inherited"[..]));
    let at = all().iter().position(|(key, _)| *key == name);
    set(name.clone(), Some(b"changed".to_vec())).unwrap();
    let walked = all();
    let hits: Vec<_> = walked.iter().enumerate().filter(|(_, (key, _))| *key == name).collect();
    assert_eq!(hits.len(), 1);
    assert_eq!((Some(hits[0].0), hits[0].1.1.as_slice()), (at, &b"changed"[..]));
    set(name.clone(), None).unwrap();
    assert_eq!(get(&name), None);
    assert!(!all().iter().any(|(key, _)| *key == name));
    println!("[walked]");
}

/// A variable the program started with is replaced in its place and can be removed from the walk.
#[test]
fn a_change_to_an_inherited_variable_replaces_it_in_the_walk() {
    let mut child = this_binary();
    child.env(INHERITED, "inherited");
    let (status, stdout) = in_a_child(child, "env::tests::inherited_child", "1");
    assert_eq!((status, stdout.contains("[walked]")), (Some(0), true), "{stdout}");
}

/// In a child started with `NEOC_LUTE_PROCESS_EQ=B=x`: what the name `NEOC_LUTE_PROCESS_EQ=B` finds.
#[test]
#[ignore = "run in a child process by a_name_holding_equals_is_looked_up_as_the_systems_getenv_looks"]
fn equals_child() {
    if !in_the_child() {
        return;
    }
    let found = get(b"NEOC_LUTE_PROCESS_EQ=B").map(|value| String::from_utf8_lossy(&value).into_owned());
    println!("[{found:?}]");
}

/// A name holding `=` is the C library's to look up, as Lute's `getenv` is: glibc finds the variable whose name and
/// value begin with it (`x`, for `A=B` when `A` is `B=x`); Apple's reads the name up to its `=`; musl's finds no name
/// that holds `=`. Asserted for those three, the C libraries neoc is built against on Unix.
#[cfg(all(unix, any(target_env = "gnu", target_env = "musl", target_vendor = "apple")))]
#[test]
fn a_name_holding_equals_is_looked_up_as_the_systems_getenv_looks() {
    let mut child = this_binary();
    child.env("NEOC_LUTE_PROCESS_EQ", "B=x");
    let (status, stdout) = in_a_child(child, "env::tests::equals_child", "1");
    assert_eq!(status, Some(0), "{stdout}");
    let expected = if cfg!(target_vendor = "apple") {
        Some("B=x")
    } else if cfg!(target_env = "musl") {
        None
    } else {
        Some("x")
    };
    assert!(stdout.contains(&format!("[{:?}]", expected.map(str::to_owned))), "{stdout}");
}

#[test]
fn a_name_setenv_refuses_is_refused() {
    assert!(set(Vec::new(), Some(b"x".to_vec())).is_err());
    assert!(set(b"A=B".to_vec(), None).is_err());
    assert_eq!(get(b"NEOC_LUTE_PROCESS_NO_SUCH=B"), None);
    assert_eq!(get(b""), None);
}

#[test]
fn a_name_is_matched_as_the_system_matches_it() {
    let (upper, mixed) = (b"NEOC_LUTE_PROCESS_CASE_TEST".to_vec(), b"Neoc_Lute_Process_Case_Test".to_vec());
    set(mixed.clone(), Some(b"v".to_vec())).unwrap();
    let walked = all().iter().filter(|(key, _)| key.eq_ignore_ascii_case(&upper)).count();
    if cfg!(windows) {
        // one variable, whichever case names it
        assert_eq!(get(&upper).as_deref(), Some(&b"v"[..]));
        set(upper.clone(), Some(b"w".to_vec())).unwrap();
        assert_eq!(get(&mixed).as_deref(), Some(&b"w"[..]));
        assert_eq!(walked, 1);
        set(upper.clone(), None).unwrap();
        assert_eq!(get(&mixed), None);
    } else {
        assert_eq!(get(&upper), None);
        assert_eq!(walked, 1);
        set(mixed.clone(), None).unwrap();
    }
    assert!(super::same_name(b"X", b"X"));
    assert_eq!(super::same_name(b"Path", b"PATH"), cfg!(windows));
    assert_eq!(super::same_name("straße".as_bytes(), "STRAßE".as_bytes()), cfg!(windows));
    assert!(!super::same_name("STRAßE".as_bytes(), b"STRASSE"));
}

/// Windows' ordinal comparison makes each code unit upper case alone: never one into two, never across a
/// surrogate pair.
#[test]
fn the_ordinal_upper_case_is_one_code_unit_for_one() {
    let upper = |name: &str| String::from_utf16(&super::ordinal_upper(name.as_bytes())).unwrap();
    assert_eq!(upper("Path_x9"), "PATH_X9");
    assert_eq!(upper("straße"), "STRAßE");
    assert_eq!(upper("ǅé"), "ǄÉ");
    // `𐐨` (U+10428) has an upper case, `𐐀`, but only as a pair, which Windows does not look at
    assert_eq!(upper("𐐨"), "𐐨");
    assert_ne!(super::ordinal_upper("STRAßE".as_bytes()), super::ordinal_upper(b"STRASSE"));
}
