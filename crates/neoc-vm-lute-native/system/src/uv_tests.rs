use super::{UV_TEXT, strerror};

#[test]
fn each_error_number_is_worded_as_libuv_words_it() {
    for (code, text) in UV_TEXT {
        assert_eq!(strerror(code.raw_os_error()), text);
    }
    assert_eq!(strerror(rustix::io::Errno::PERM.raw_os_error()), "operation not permitted");
    assert_eq!(strerror(rustix::io::Errno::NOENT.raw_os_error()), "no such file or directory");
}

#[test]
fn an_error_number_libuv_is_not_asked_about_here_is_unknown() {
    assert_eq!(strerror(rustix::io::Errno::PIPE.raw_os_error()), "unknown error");
}
