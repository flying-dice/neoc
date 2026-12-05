use miette::Diagnostic;
use thiserror::Error;

#[derive(Error, Diagnostic, Debug)]
pub enum NeocError {
    #[error("{message}")]
    #[diagnostic(code(neoc::E0001))]
    ModuleNotFound {
        message: String,
        #[help]
        suggestion: Option<String>,
        #[source_code]
        src: miette::NamedSource<String>,
        #[label("module required here")]
        span: miette::SourceSpan,
    },

    #[error("{message}")]
    #[diagnostic(code(neoc::E0004))]
    PermissionDenied {
        message: String,
        #[help]
        help: String,
        #[source_code]
        src: miette::NamedSource<String>,
        #[label("loaded here")]
        span: miette::SourceSpan,
    },

    #[error("{message}")]
    #[diagnostic(code(neoc::E0005))]
    UnknownAllowed {
        message: String,
        #[help]
        help: Option<String>,
    },

    #[error("{0}")]
    #[diagnostic(
        code(neoc::E0006),
        help("neoc.json is {{ \"allow\": [\"lib:http\", \"std:fs\"] }}")
    )]
    Config(String),

    #[error("embedded payload corrupt")]
    #[diagnostic(code(neoc::E0002))]
    CorruptPayload {
        #[help]
        detail: String,
    },

    #[error("engine initialisation failed: {0}")]
    #[diagnostic(code(neoc::E0003))]
    EngineInit(String),

    #[error("{0}")]
    #[diagnostic()]
    Runtime(String),
}

/// Where a failing `require` is written: the file named `chunk` and its text, which is `entry`'s own when the `require`
/// is in the entry script and otherwise what `files` reads for it (nothing, when it cannot be read).
fn framed(
    chunk: Option<&str>,
    entry: &str,
    entry_source: &str,
    files: &dyn Fn(&str) -> Option<String>,
) -> (String, String) {
    match chunk.filter(|chunk| *chunk != entry) {
        Some(chunk) => (chunk.to_owned(), files(chunk).unwrap_or_default()),
        None => (entry.to_owned(), entry_source.to_owned()),
    }
}

/// The error `require` raises for a module the script may not load, as a diagnostic at the `require`, in the file the
/// `require` is in.
pub fn extract_permission_error(
    error: &mlua::Error,
    source: &str,
    path: &str,
    files: &dyn Fn(&str) -> Option<String>,
) -> Option<NeocError> {
    let msg = format!("{error}");
    let inner = msg[msg.find("require: permission denied for module")?..]
        .lines()
        .next()?;
    let (message, help) = inner.split_once(" — ")?;
    // the loader names the call site itself: `... module "lib:http" at scripts/a.lua:12`
    let (message, site) = message.rsplit_once(" at ")?;
    let (chunk, line) = site.rsplit_once(':').map_or((None, 0), |(chunk, line)| {
        (Some(chunk), line.parse::<usize>().unwrap_or(0))
    });
    let (path, source) = framed(chunk, path, source, files);
    Some(NeocError::PermissionDenied {
        message: message.to_string(),
        help: help.to_string(),
        span: require_span_at(&source, line),
        src: miette::NamedSource::new(path, source),
    })
}

/// The error for a module named in `--allow` or `neoc.json` that does not exist, with the closest names.
pub fn unknown_allowed(name: &str, origin: &str, known: &[&str]) -> NeocError {
    let detail = neoc_vm::modules::unknown_module(name, known).to_string();
    let (suggestion, available) = parse_require_message(&detail);
    let help: Vec<String> = suggestion.into_iter().chain(available).collect();
    NeocError::UnknownAllowed {
        message: format!("unknown module {name:?} in {origin}"),
        help: (!help.is_empty()).then(|| help.join("\n")),
    }
}

/// The error `require` raises for a module no loader found (`module 'x' not found:` and a line from each loader), as a
/// diagnostic at the `require` (in the file it is in), with the closest names and the files that were looked for.
pub fn extract_require_error(
    error: &mlua::Error,
    source: &str,
    path: &str,
    files: &dyn Fn(&str) -> Option<String>,
) -> Option<NeocError> {
    let msg = format!("{error}");
    let start = msg[..msg.find("' not found:")?].rfind("module '")?;
    // what `require` says ends where the traceback starts
    let said = msg[start..].split("\nstack traceback:").next()?;
    let mut lines = said.lines();
    let message = lines.next()?.trim_end_matches(':').to_string();

    let (suggestion, available) = parse_require_message(said);
    let mut help_parts: Vec<String> = suggestion.into_iter().chain(available).collect();
    // what the loaders after the preload one said: the places looked for a file or library, or why not
    let tried: Vec<&str> = lines
        .map(str::trim)
        .filter(|line| !line.starts_with("no field"))
        .collect();
    if !tried.is_empty() {
        help_parts.push(format!("tried:\n  {}", tried.join("\n  ")));
    }
    let help = (!help_parts.is_empty()).then(|| help_parts.join("\n"));

    let (path, source) = framed(chunk_name(&msg), path, source, files);
    Some(NeocError::ModuleNotFound {
        message,
        suggestion: help,
        span: find_require_span(&source, &msg),
        src: miette::NamedSource::new(path, source),
    })
}

fn parse_require_message(msg: &str) -> (Option<String>, Option<String>) {
    let suggestion = msg.find("did you mean ").map(|i| {
        let rest = &msg[i..];
        rest.find('?')
            .map(|end| rest[..=end].to_string())
            .unwrap_or_else(|| rest.to_string())
    });

    // what is available ends with the line
    let available = msg
        .find("available: ")
        .map(|i| msg[i..].lines().next().unwrap_or("").to_string());

    (suggestion, available)
}

fn find_require_span(source: &str, traceback: &str) -> miette::SourceSpan {
    match extract_line_number(traceback) {
        Some(line_num) => require_span_at(source, line_num),
        None => (0, 0).into(),
    }
}

/// The `require(...)` call on the 1-based `line_num`, or the whole line when it has none.
fn require_span_at(source: &str, line_num: usize) -> miette::SourceSpan {
    let mut offset = 0;
    for (i, line) in source.split_inclusive('\n').enumerate() {
        if i + 1 == line_num {
            let trimmed = line.trim_end_matches(['\r', '\n']);
            if let Some(col) = trimmed.find("require") {
                let len = trimmed[col..]
                    .find(')')
                    .map(|e| e + 1)
                    .unwrap_or(trimmed.len() - col);
                return (offset + col, len).into();
            }
            return (offset, trimmed.len()).into();
        }
        offset += line.len();
    }
    (0, 0).into()
}

/// The name of the chunk an error says it happened in: `other.luau` of `[string "other.luau"]:1: ...`.
fn chunk_name(message: &str) -> Option<&str> {
    let after = &message[message.find("[string \"")? + "[string \"".len()..];
    after
        .split("\"]:")
        .next()
        .filter(|name| name.len() < after.len())
}

fn extract_line_number(traceback: &str) -> Option<usize> {
    // Anchor on the mlua/Lua chunk marker `]:LINE:`. The chunk name is
    // wrapped in `[string "..."]`, so `]:` reliably terminates it.
    let after = traceback.split("]:").nth(1)?;
    let line_str = after.split(':').next()?;
    line_str.trim().parse::<usize>().ok().filter(|&n| n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_permission_error_becomes_a_diagnostic_with_the_fixes_as_help() {
        let raw = r#"[string "t.lua"]:2: require: permission denied for module "lib:http" at t.lua:2 — not allowed. Add it to neoc.json"#;
        let err = mlua::Error::external(raw);
        let src = "local x = 1\nlocal h = require(\"lib:http\")\n";
        let Some(NeocError::PermissionDenied {
            message,
            help,
            span,
            ..
        }) = extract_permission_error(&err, src, "t.lua", &|_| None)
        else {
            panic!("expected PermissionDenied");
        };
        assert_eq!(
            message,
            r#"require: permission denied for module "lib:http""#
        );
        assert_eq!(help, "not allowed. Add it to neoc.json");
        assert_eq!(
            &src[span.offset()..span.offset() + span.len()],
            r#"require("lib:http")"#
        );
    }

    #[test]
    fn a_misspelled_allowed_module_lists_the_close_one() {
        let NeocError::UnknownAllowed { message, help } =
            unknown_allowed("lib:jsn", "--allow", &["lib:json", "lib:base64"])
        else {
            panic!("expected UnknownAllowed");
        };
        assert_eq!(message, r#"unknown module "lib:jsn" in --allow"#);
        assert!(help.unwrap().contains(r#"did you mean "lib:json"?"#));
    }

    #[test]
    fn a_refusal_in_another_file_is_framed_with_that_files_text() {
        let raw = r#"[string "main.luau"]:2: require: permission denied for module "std:fs" at other.luau:1 — not allowed. Add it"#;
        let err = mlua::Error::external(raw);
        let other = |chunk: &str| {
            (chunk == "other.luau").then(|| "local fs = require(\"std:fs\")".to_owned())
        };
        let Some(NeocError::PermissionDenied { src, span, .. }) =
            extract_permission_error(&err, "entry text", "main.luau", &other)
        else {
            panic!("expected PermissionDenied");
        };
        assert_eq!(src.name(), "other.luau");
        assert_eq!(span.offset(), "local fs = ".len());
    }

    #[test]
    fn a_chunks_name_is_read_from_the_error() {
        assert_eq!(
            chunk_name(r#"runtime error: [string "a/b.luau"]:3: boom"#),
            Some("a/b.luau")
        );
        assert_eq!(chunk_name("no chunk here"), None);
    }

    #[test]
    fn extract_line_number_parses_mlua_traceback() {
        let tb = r#"runtime error: [string "test.lua"]:3: require: unknown module"#;
        assert_eq!(extract_line_number(tb), Some(3));
    }

    #[test]
    fn extract_line_number_returns_none_when_no_chunk_marker() {
        assert_eq!(extract_line_number("no traceback here"), None);
    }

    #[test]
    fn extract_line_number_ignores_leading_numbers_in_message() {
        // Bare number anywhere — without `]:` anchor — must not match.
        assert_eq!(extract_line_number("port 8080: connection refused"), None);
    }

    #[test]
    fn extract_line_number_handles_chunk_with_numeric_name() {
        let tb = r#"[string "8080.lua"]:42: boom"#;
        assert_eq!(extract_line_number(tb), Some(42));
    }

    #[test]
    fn parse_require_message_extracts_did_you_mean() {
        let msg = r#"require: unknown module "lib:jsn" — did you mean "lib:json"? available: lib:json, lib:base64"#;
        let (sug, avail) = parse_require_message(msg);
        assert_eq!(sug.as_deref(), Some(r#"did you mean "lib:json"?"#));
        assert_eq!(avail.as_deref(), Some("available: lib:json, lib:base64"));
    }

    #[test]
    fn parse_require_message_no_match_returns_none() {
        let (sug, avail) = parse_require_message(r#"require: unknown module "foo""#);
        assert!(sug.is_none());
        assert!(avail.is_none());
    }

    #[test]
    fn find_require_span_lf_source_points_at_require_call() {
        let src = "local x = 1\nrequire(\"lib:jsn\")\nprint(x)\n";
        let tb = r#"[string "t.lua"]:2: require: unknown"#;
        let span: miette::SourceSpan = find_require_span(src, tb);
        let start = span.offset();
        let len = span.len();
        let slice = &src[start..start + len];
        assert_eq!(slice, r#"require("lib:jsn")"#);
    }

    #[test]
    fn find_require_span_crlf_source_accounts_for_carriage_return() {
        let src = "local x = 1\r\nrequire(\"lib:jsn\")\r\nprint(x)\r\n";
        let tb = r#"[string "t.lua"]:2: require: unknown"#;
        let span: miette::SourceSpan = find_require_span(src, tb);
        let start = span.offset();
        let len = span.len();
        let slice = &src[start..start + len];
        assert_eq!(slice, r#"require("lib:jsn")"#);
    }

    #[test]
    fn find_require_span_returns_zero_when_no_line_number() {
        let span: miette::SourceSpan = find_require_span("anything", "no chunk here");
        assert_eq!(span.offset(), 0);
        assert_eq!(span.len(), 0);
    }

    #[test]
    fn extract_require_error_skips_non_require_messages() {
        let err = mlua::Error::external("totally unrelated boom");
        assert!(extract_require_error(&err, "src", "p", &|_| None).is_none());
    }

    #[test]
    fn extract_require_error_builds_module_not_found_with_help() {
        let raw = "module 'lib:jsn' not found:\n\tno field package.preload['lib:jsn'] — did you mean \"lib:json\"? available: lib:json\n\tno file './lib:jsn.luau'";
        let err = mlua::Error::external(raw);
        let src = "require(\"lib:jsn\")\n";
        let neoc = extract_require_error(&err, src, "t.lua", &|_| None).expect("should classify");
        let NeocError::ModuleNotFound {
            message,
            suggestion,
            ..
        } = neoc
        else {
            panic!("expected ModuleNotFound");
        };
        assert_eq!(message, "module 'lib:jsn' not found");
        let help = suggestion.expect("help present");
        assert!(help.contains(r#"did you mean "lib:json"?"#));
        assert!(help.contains("available: lib:json\n"));
        assert!(help.contains("tried:\n  no file './lib:jsn.luau'"));
    }
}
