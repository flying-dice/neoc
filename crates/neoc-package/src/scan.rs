//! What a Luau source says in plain text: the modules it `require`s by literal name, and where it points `package.cpath`.

use std::collections::BTreeSet;

/// The names a Luau source `require`s as a string literal: `require("x")`, `require('x')` and `require "x"`. Names
/// built at run time can't be found. A mention in a comment counts too: finding too much is the safe error for a
/// caller that checks what it found.
#[must_use]
pub fn literal_requires(source: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let bytes = source.as_bytes();
    let mut from = 0;
    while let Some(at) = source[from..].find("require") {
        let start = from + at;
        let mut i = start + "require".len();
        from = i;
        let word_before = start > 0
            && (bytes[start - 1].is_ascii_alphanumeric() || matches!(bytes[start - 1], b'_' | b'.' | b':'));
        if word_before || bytes.get(i).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') {
            continue;
        }
        let skip_space = |mut i: usize| {
            while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
                i += 1;
            }
            i
        };
        i = skip_space(i);
        if bytes.get(i) == Some(&b'(') {
            i = skip_space(i + 1);
        }
        let Some(&quote) = bytes.get(i).filter(|b| **b == b'"' || **b == b'\'') else { continue };
        let name_start = i + 1;
        if let Some(len) = source[name_start..].find(quote as char) {
            found.insert(source[name_start..name_start + len].to_owned());
        }
    }
    found
}

/// The templates a Luau source puts on `package.cpath` by assigning a string literal to it
/// (`package.cpath = "./target/release/lib?.so;" .. package.cpath`): the places a script looks for its own native
/// libraries, for whoever has to find them without running it. A value built at run time can't be found.
#[must_use]
pub fn literal_cpath_templates(source: &str) -> Vec<String> {
    const TARGET: &str = "package.cpath";
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(at) = rest.find(TARGET) {
        rest = &rest[at + TARGET.len()..];
        let Some(assigned) = rest.trim_start().strip_prefix('=').filter(|after| !after.starts_with('=')) else { continue };
        let Some(literal) = assigned.trim_start().strip_prefix(['"', '\'']) else { continue };
        let quote = assigned.trim_start().chars().next().unwrap_or('"');
        if let Some(end) = literal.find(quote) {
            found.extend(literal[..end].split(';').filter(|template| !template.is_empty()).map(str::to_owned));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_names_are_found_and_computed_ones_are_not() {
        let source = r#"
local http = require("neocloud:http")
local json = require('lib:json')
local time = require  "std:time"
local spaced = require( "my_lib" )
local dynamic = require("neocloud:" .. name)
local lookalike = my_require("lib:csv")
local field = obj.require("lib:hex")
"#;
        let expected: BTreeSet<String> =
            ["my_lib", "neocloud:", "neocloud:http", "lib:json", "std:time"].iter().map(|n| (*n).to_owned()).collect();
        assert_eq!(literal_requires(source), expected);
        assert!(literal_requires("return 1").is_empty());
        assert!(literal_requires("require(").is_empty() && literal_requires("require(\"unterminated").is_empty());
    }

    #[test]
    fn the_templates_a_script_gives_package_cpath_are_found() {
        let source = "package.cpath = \"./target/release/lib?.dylib;./target/release/lib?.so;\" .. package.cpath\n\
                      package.cpath = './native/?.so'\nif package.cpath == 'x' then end\npackage.cpath = dir .. '/?.so'";
        assert_eq!(
            literal_cpath_templates(source),
            ["./target/release/lib?.dylib", "./target/release/lib?.so", "./native/?.so"]
        );
        assert!(literal_cpath_templates("return 1").is_empty());
    }
}
