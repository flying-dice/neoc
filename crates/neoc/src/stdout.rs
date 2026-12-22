//! When a script's `print` leaves the program.
//!
//! Luau's `print` writes through C's `stdout`, which holds whole blocks back unless it is a terminal: a service whose
//! output is a pipe or a file would show nothing until it ends, and lose what is held if it is killed. (Rust's own
//! `stdout`, which `@lute/io` writes through, is a buffer apart and already goes out line by line.)

// setting how C's `stdout` is buffered is a call into the C library, which has no safe wrapper
#![allow(unsafe_code)]

use libc::{FILE, c_int};

/// Each line goes out as its newline is written.
#[cfg(not(windows))]
const MODE: c_int = libc::_IOLBF;
/// Windows' C library takes `_IOLBF` as full buffering, so there nothing is held back at all.
#[cfg(windows)]
const MODE: c_int = libc::_IONBF;

#[cfg(not(windows))]
unsafe extern "C" {
    /// C's `stdout`, by the name the C library exports it under.
    #[cfg_attr(target_vendor = "apple", link_name = "__stdoutp")]
    #[cfg_attr(not(target_vendor = "apple"), link_name = "stdout")]
    static mut C_STDOUT: *mut FILE;
}

#[cfg(windows)]
unsafe extern "C" {
    /// What C's `stdin`, `stdout` and `stderr` macros call, with 0, 1 and 2.
    fn __acrt_iob_func(index: std::ffi::c_uint) -> *mut FILE;
}

/// Makes every line `print` writes leave the program before `print` returns, whatever standard output is. Call it
/// before anything is written to C's `stdout`, which is when C allows its buffering to be set.
pub fn write_each_line_at_once() {
    // SAFETY: C sets `stdout` up before `main` and nothing in this program replaces it, so this reads a valid pointer
    #[cfg(not(windows))]
    let stdout = unsafe { C_STDOUT };
    // SAFETY: 1 is `stdout`, one of the three streams the function takes
    #[cfg(windows)]
    let stdout = unsafe { __acrt_iob_func(1) };
    // SAFETY: `stdout` is C's open stream, and with a null buffer the library allocates its own
    let refused = unsafe { libc::setvbuf(stdout, std::ptr::null_mut(), MODE, 0) };
    debug_assert_eq!(
        refused, 0,
        "C refuses only an unknown mode or a closed stream"
    );
}

#[cfg(test)]
mod tests;
