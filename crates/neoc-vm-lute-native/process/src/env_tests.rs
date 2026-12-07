//! Unit tests of `env.rs`: the record of the script's changes to the environment.

use super::{all, get, set};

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

/// A variable the program started with is replaced in its place and can be removed from the walk; both are put
/// back at the end so the tests that start processes see what they did.
#[test]
fn a_change_to_an_inherited_variable_replaces_it_in_the_walk() {
    // cargo sets this for a test it runs; without it there is nothing inherited to change
    let name = b"CARGO_PKG_NAME".to_vec();
    let Some(original) = get(&name) else { return };
    set(name.clone(), Some(b"changed".to_vec())).unwrap();
    let walked = all();
    let hits: Vec<_> = walked.iter().filter(|(key, _)| *key == name).collect();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].1, b"changed");
    set(name.clone(), None).unwrap();
    assert!(!all().iter().any(|(key, _)| *key == name));
    set(name.clone(), Some(original.clone())).unwrap();
    assert_eq!(get(&name), Some(original));
}

#[test]
fn a_name_setenv_refuses_is_refused() {
    assert!(set(Vec::new(), Some(b"x".to_vec())).is_err());
    assert!(set(b"A=B".to_vec(), None).is_err());
    assert_eq!(get(b"A=B"), None);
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
