//! What a Luau source says in plain text: the modules it `require`s by literal name, and where it points `package.cpath`.

use std::collections::BTreeSet;

/// One `require` call in a Luau source.
struct Call {
    /// The 1-based line it is on.
    line: usize,
    /// The string literal it starts with, if any (all of the name unless it is computed).
    literal: Option<String>,
    /// Whether the name is built at run time: `require(name)`, `require("a" .. b)`.
    computed: bool,
    /// Whether it sits after a `--` on its line.
    commented: bool,
}

/// The `require` calls in `source`: `require("x")`, `require('x')`, `require "x"`, and any call with another argument.
fn calls(source: &str) -> Vec<Call> {
    let mut found = Vec::new();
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
        let parenthesised = bytes.get(i) == Some(&b'(');
        if parenthesised {
            i = skip_space(i + 1);
        }
        let line_start = source[..start].rfind('\n').map_or(0, |n| n + 1);
        let call = |literal: Option<String>, computed: bool| Call {
            line: source[..start].matches('\n').count() + 1,
            literal,
            computed,
            commented: source[line_start..start].contains("--"),
        };
        match bytes.get(i) {
            Some(&quote) if quote == b'"' || quote == b'\'' => {
                let name_start = i + 1;
                let Some(len) = source[name_start..].find(quote as char) else { continue };
                let after = skip_space(name_start + len + 1);
                // `require("a" .. b)` builds its name: the literal is only a part of it
                let whole = !parenthesised || bytes.get(after) == Some(&b')');
                found.push(call(Some(source[name_start..name_start + len].to_owned()), !whole));
            }
            Some(&byte) if parenthesised && byte != b')' => found.push(call(None, true)),
            _ => {}
        }
    }
    found
}

/// The names a Luau source `require`s as a string literal: `require("x")`, `require('x')` and `require "x"`. Names
/// built at run time can't be found. A mention in a comment counts too: finding too much is the safe error for a
/// caller that checks what it found.
#[must_use]
pub fn literal_requires(source: &str) -> BTreeSet<String> {
    calls(source).into_iter().filter_map(|call| call.literal).collect()
}

/// The lines of the `require` calls in a Luau source whose name is computed (`require(name)`, `require("a" .. b)`),
/// which no one can follow without running the code. Calls in a comment are not counted.
#[must_use]
pub(crate) fn computed_requires(source: &str) -> Vec<usize> {
    calls(source).into_iter().filter(|call| call.computed && !call.commented).map(|call| call.line).collect()
}

/// The lines where a Luau source assigns `package.path`, which changes where its later `require`s look: files found only
/// through the new value can't be known without running the code. A mention in a comment, or a comparison, is not one.
#[must_use]
pub(crate) fn package_path_assignments(source: &str) -> Vec<usize> {
    const TARGET: &str = "package.path";
    source
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let code = line.split("--").next().unwrap_or_default();
            let mut rest = code;
            while let Some(at) = rest.find(TARGET) {
                let before = code[..code.len() - rest.len() + at].chars().next_back();
                rest = &rest[at + TARGET.len()..];
                let assigned =
                    rest.trim_start().strip_prefix('=').is_some_and(|after| !after.starts_with('='));
                if assigned && !before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '.')) {
                    return Some(index + 1);
                }
            }
            None
        })
        .collect()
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
        let Some(assigned) = rest.trim_start().strip_prefix('=').filter(|after| !after.starts_with('='))
        else {
            continue;
        };
        let Some(literal) = assigned.trim_start().strip_prefix(['"', '\'']) else { continue };
        let quote = assigned.trim_start().chars().next().unwrap_or('"');
        if let Some(end) = literal.find(quote) {
            found
                .extend(literal[..end].split(';').filter(|template| !template.is_empty()).map(str::to_owned));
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
local json = require('@neoc/json')
local time = require  "@neoc/time"
local spaced = require( "my_lib" )
local dynamic = require("neocloud:" .. name)
local lookalike = my_require("@neoc/csv")
local field = obj.require("@neoc/hex")
"#;
        let expected: BTreeSet<String> = ["my_lib", "neocloud:", "neocloud:http", "@neoc/json", "@neoc/time"]
            .iter()
            .map(|n| (*n).to_owned())
            .collect();
        assert_eq!(literal_requires(source), expected);
        assert!(literal_requires("return 1").is_empty());
        assert!(
            literal_requires("require(").is_empty() && literal_requires("require(\"unterminated").is_empty()
        );
    }

    #[test]
    fn computed_requires_are_found_with_their_lines_and_literal_ones_are_not() {
        let source = "local a = require('a')\nlocal b = require(name)\n-- require(skipped)\nlocal c = require(\"x:\" .. kind)\nlocal d = require \"d\"\nlocal e = require( 'e' )\nlocal f = require";
        assert_eq!(computed_requires(source), [2, 4]);
        assert!(computed_requires("return 1").is_empty());
    }

    #[test]
    fn an_assignment_to_package_path_is_found_with_its_line() {
        let source = "local p = package.path\npackage.path = './extra/?.luau;' .. package.path\nif package.path == 'x' then end\n-- package.path = 'c'\nmy.package.path = 'n'\n  package.path='z'";
        assert_eq!(package_path_assignments(source), [2, 6]);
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
