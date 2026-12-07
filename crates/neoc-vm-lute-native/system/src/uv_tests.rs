use super::{UV_TEXT, UV_TEXT_HERE, strerror};

#[test]
fn each_error_number_is_worded_as_libuv_words_it() {
    for (code, text) in UV_TEXT.iter().chain(UV_TEXT_HERE) {
        assert_eq!(strerror(code.raw_os_error()), *text);
    }
    assert_eq!(strerror(rustix::io::Errno::PERM.raw_os_error()), "operation not permitted");
    assert_eq!(strerror(rustix::io::Errno::NOENT.raw_os_error()), "no such file or directory");
}

#[test]
fn an_error_number_libuv_has_no_name_for_is_unknown_system_error_n() {
    assert_eq!(strerror(4000), "Unknown system error -4000");
    assert_eq!(strerror(rustix::io::Errno::CHILD.raw_os_error()), "Unknown system error -10");
}

#[test]
fn the_errors_libuv_names_keep_its_text() {
    assert_eq!(strerror(rustix::io::Errno::NOEXEC.raw_os_error()), "exec format error");
    assert_eq!(strerror(rustix::io::Errno::HOSTDOWN.raw_os_error()), "host is down");
    assert_eq!(strerror(rustix::io::Errno::PIPE.raw_os_error()), "broken pipe");
    assert_eq!(strerror(rustix::io::Errno::AGAIN.raw_os_error()), "resource temporarily unavailable");
}
