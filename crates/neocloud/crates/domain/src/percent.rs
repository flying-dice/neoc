//! Percent-encoding, the one home for both directions.

use std::fmt::Write as _;

/// Percent-encode everything but unreserved characters (`A-Z a-z 0-9 - _ . ~`).
pub fn encode(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
        out
    })
}

/// Form-style decoding: `+` is a space and `%XX` a byte; an invalid escape stays as it is, bad UTF-8 is replaced.
pub fn decode_form(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[i], hex) {
            (b'+', _) => out.push(b' '),
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 2;
            }
            (byte, _) => out.push(byte),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::{decode_form, encode};

    #[test]
    fn decodes_plus_and_escapes() {
        assert_eq!(decode_form("a+b%20c%C3%A9"), "a b cé");
    }

    #[test]
    fn keeps_an_invalid_escape() {
        assert_eq!(decode_form("100%zz%4"), "100%zz%4");
    }

    #[test]
    fn encodes_all_but_unreserved() {
        assert_eq!(encode("group/pro ject~1"), "group%2Fpro%20ject~1");
        assert_eq!(decode_form(&encode("a b/é")), "a b/é");
    }
}
