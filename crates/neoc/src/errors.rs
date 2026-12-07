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
        help("neoc.json is {{ \"allow\": [\"@neoc/http\", \"@neoc/fs\"] }}")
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
    // the loader names the call site itself: `... module "@neoc/http" at scripts/a.lua:12`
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
    let help: Vec<String> = if let Some(now) = neoc_vm::modules::renamed(name) {
        vec![format!("{name} is now {now}")]
    } else {
        let detail = neoc_vm::modules::unknown_module(name, known).to_string();
        let (suggestion, available) = parse_require_message(&detail);
        suggestion.into_iter().chain(available).collect()
    };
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
    let raised = raised_by_require(error)?;
    let (said, message) = not_found_in(&raised)?;
    let msg = format!("{error}");
    let mut lines = said.lines();
    lines.next();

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

    let place = position(&msg);
    let (path, source) = framed(place.map(|(chunk, _)| chunk), path, source, files);
    Some(NeocError::ModuleNotFound {
        message,
        suggestion: help,
        span: place.map_or((0, 0).into(), |(_, line)| require_span_at(&source, line)),
        src: miette::NamedSource::new(path, source),
    })
}

/// What the failed `require` raised, when `error` is that failure itself: the error the loader or the resolver returned,
/// as it reached the script's top through the `require` callback (or callbacks, for a module that requires) that raised
/// it, or rethrown as it is (`error(err)`). A script's own error that only quotes one (`error("no backend: " ..
/// tostring(err))`) is a plain error of the script's, raised by `error`, and keeps its message and its report.
fn raised_by_require(error: &mlua::Error) -> Option<String> {
    let mlua::Error::CallbackError { cause, .. } = error else {
        return None;
    };
    match cause.as_ref() {
        nested @ mlua::Error::CallbackError { .. } => raised_by_require(nested),
        mlua::Error::RuntimeError(said) => Some(said.clone()),
        mlua::Error::ExternalError(said) => Some(said.to_string()),
        _ => None,
    }
}

/// What `require` said of a module it did not find, and the diagnostic's message for it, when `raised` is that and
/// nothing else. It is said one of two ways:
/// - by `package.loaders`, for a name looked up there: `module 'x' not found:` and a line from each loader;
/// - by the resolver, for a name below a mount that is no module there (`@neoc/jsn`): `require: unknown module
///   "@neoc/jsn"` and the closest names, on one line. It is the same failure, so it is told the same way.
fn not_found_in(raised: &str) -> Option<(&str, String)> {
    const UNKNOWN: &str = "require: unknown module \"";
    if raised.starts_with("module '") {
        let first = raised.lines().next()?;
        let message = first
            .strip_suffix(':')
            .filter(|line| line.ends_with("' not found"))?;
        return Some((raised, message.to_owned()));
    }
    let said = raised.strip_prefix(UNKNOWN)?.lines().next()?;
    let name = said.split_once('"')?.0;
    Some((raised.lines().next()?, format!("module '{name}' not found")))
}

fn parse_require_message(msg: &str) -> (Option<String>, Option<String>) {
    let suggestion = msg
        .find("did you mean ")
        .map(|i| {
            let rest = &msg[i..];
            rest.find('?')
                .map_or_else(|| rest.to_string(), |end| rest[..=end].to_string())
        })
        .or_else(|| renamed_in(msg));

    // what is available ends with the line
    let available = msg
        .find("available: ")
        .map(|i| msg[i..].lines().next().unwrap_or("").to_string());

    (suggestion, available)
}

/// What a former built-in name is called now, as `require` says it (`... — std:fs is now @neoc/fs`).
fn renamed_in(msg: &str) -> Option<String> {
    let line = msg.lines().find(|line| line.contains(" is now "))?;
    let said = line.rsplit_once(" — ").map_or(line, |(_, said)| said);
    Some(said.trim().to_owned())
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
                    .map_or(trimmed.len() - col, |e| e + 1);
                return (offset + col, len).into();
            }
            return (offset, trimmed.len()).into();
        }
        offset += line.len();
    }
    (0, 0).into()
}

/// The Luau code an error came from: the chunk and line of the innermost frame of its traceback that is a script's
/// (`other.luau:2: in function <other.luau:1>` is `("other.luau", 2)`), skipping native functions (`[C]`) and mlua's
/// own require-by-string. Chunks are named for their files (`@other.luau`), so the frame names the file as it is.
fn position(message: &str) -> Option<(&str, usize)> {
    let traceback = &message[message.find("stack traceback:")?..];
    traceback.lines().skip(1).map(str::trim).find_map(|frame| {
        let (place, _) = frame.split_once(": in ")?;
        let (chunk, line) = place.rsplit_once(':')?;
        let line = line.parse::<usize>().ok().filter(|&line| line > 0)?;
        (chunk != "[C]" && chunk != "__mlua_require" && chunk != "__neoc_require")
            .then_some((chunk, line))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_permission_error_becomes_a_diagnostic_with_the_fixes_as_help() {
        let raw = r#"t.lua:2: require: permission denied for module "@neoc/http" at t.lua:2 — not allowed. Add it to neoc.json"#;
        let err = mlua::Error::external(raw);
        let src = "local x = 1\nlocal h = require(\"@neoc/http\")\n";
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
            r#"require: permission denied for module "@neoc/http""#
        );
        assert_eq!(help, "not allowed. Add it to neoc.json");
        assert_eq!(
            &src[span.offset()..span.offset() + span.len()],
            r#"require("@neoc/http")"#
        );
    }

    #[test]
    fn a_misspelled_allowed_module_lists_the_close_one() {
        let NeocError::UnknownAllowed { message, help } =
            unknown_allowed("@neoc/jsn", "--allow", &["@neoc/json", "@neoc/base64"])
        else {
            panic!("expected UnknownAllowed");
        };
        assert_eq!(message, r#"unknown module "@neoc/jsn" in --allow"#);
        assert!(help.unwrap().contains(r#"did you mean "@neoc/json"?"#));
    }

    #[test]
    fn a_refusal_in_another_file_is_framed_with_that_files_text() {
        let raw = r#"main.luau:2: require: permission denied for module "@neoc/fs" at other.luau:1 — not allowed. Add it"#;
        let err = mlua::Error::external(raw);
        let other = |chunk: &str| {
            (chunk == "other.luau").then(|| "local fs = require(\"@neoc/fs\")".to_owned())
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
    fn the_place_is_the_innermost_frame_of_a_script() {
        let raw = "runtime error: module 'x' not found:\n\tno file './x.luau'\nstack traceback:\n\t[C]: in ?\n\ta/b.luau:3: in function <a/b.luau:1>\n\t__mlua_require:31: in function <__mlua_require:11>\n\tmain.luau:2: in function <main.luau:1>";
        assert_eq!(position(raw), Some(("a/b.luau", 3)));
    }

    #[test]
    fn a_chunk_named_with_numbers_or_colons_keeps_them() {
        let raw = "boom\nstack traceback:\n\t[C]: in ?\n\tC:/x/8080.luau:42: in function <C:/x/8080.luau:1>";
        assert_eq!(position(raw), Some(("C:/x/8080.luau", 42)));
    }

    #[test]
    fn there_is_no_place_without_a_traceback_or_a_script_frame() {
        assert_eq!(position("port 8080: connection refused"), None);
        assert_eq!(
            position("boom\nstack traceback:\n\t[C]: in ?\n\t[C]: in function 'pcall'"),
            None
        );
    }

    #[test]
    fn parse_require_message_extracts_did_you_mean() {
        let msg = r#"require: unknown module "@neoc/jsn" — did you mean "@neoc/json"? available: @neoc/json, @neoc/base64"#;
        let (sug, avail) = parse_require_message(msg);
        assert_eq!(sug.as_deref(), Some(r#"did you mean "@neoc/json"?"#));
        assert_eq!(
            avail.as_deref(),
            Some("available: @neoc/json, @neoc/base64")
        );
    }

    #[test]
    fn parse_require_message_no_match_returns_none() {
        let (sug, avail) = parse_require_message(r#"require: unknown module "foo""#);
        assert!(sug.is_none());
        assert!(avail.is_none());
    }

    #[test]
    fn the_require_span_points_at_the_require_call() {
        for src in [
            "local x = 1\nrequire(\"@neoc/jsn\")\nprint(x)\n",
            "local x = 1\r\nrequire(\"@neoc/jsn\")\r\nprint(x)\r\n",
        ] {
            let span = require_span_at(src, 2);
            assert_eq!(
                &src[span.offset()..span.offset() + span.len()],
                r#"require("@neoc/jsn")"#
            );
        }
        let span = require_span_at("anything", 0);
        assert_eq!((span.offset(), span.len()), (0, 0));
    }

    /// The error a `require` that failed raises, as it reaches the script's top: what the loader or the resolver said,
    /// through the callback that said it.
    fn failed_require(cause: mlua::Error, traceback: &str) -> mlua::Error {
        mlua::Error::CallbackError {
            traceback: traceback.to_owned(),
            cause: std::sync::Arc::new(cause),
        }
    }

    #[test]
    fn extract_require_error_skips_non_require_messages() {
        let err = mlua::Error::external("totally unrelated boom");
        assert!(extract_require_error(&err, "src", "p", &|_| None).is_none());
        let other = failed_require(mlua::Error::external("boom"), "stack traceback:");
        assert!(extract_require_error(&other, "src", "p", &|_| None).is_none());
        let neither = failed_require(
            mlua::Error::MemoryError("out".to_owned()),
            "stack traceback:",
        );
        assert!(extract_require_error(&neither, "src", "p", &|_| None).is_none());
    }

    #[test]
    fn a_script_error_that_quotes_a_failed_require_keeps_its_own_message() {
        // `error("Cannot load the configured JSON backend: " .. tostring(err))` after a `pcall(require, ...)`
        let wrapped = mlua::Error::RuntimeError(
            "./w.luau:2: Cannot load the configured JSON backend: runtime error: module 'nothing' not found:\n\t\
             no file './nothing.luau'\nstack traceback:\n\t[C]: in function 'error'\n\t./w.luau:2: in main chunk"
                .to_owned(),
        );
        assert!(extract_require_error(&wrapped, "", "./w.luau", &|_| None).is_none());
        // so it is, when the script's error is raised from a callback of its own
        let quoted = failed_require(
            mlua::Error::RuntimeError(
                "no backend: require: unknown module \"@neoc/jsn\" — did you mean \"@neoc/json\"?"
                    .to_owned(),
            ),
            "stack traceback:\n\t./w.luau:2: in main chunk",
        );
        assert!(extract_require_error(&quoted, "", "./w.luau", &|_| None).is_none());
        let not_said = failed_require(
            mlua::Error::RuntimeError("module 'x' is not offered here".to_owned()),
            "stack traceback:",
        );
        assert!(extract_require_error(&not_said, "", "./w.luau", &|_| None).is_none());
    }

    #[test]
    fn extract_require_error_builds_module_not_found_with_help() {
        let raw = "module 'jsn' not found:\n\tno field package.preload['jsn'] — did you mean \"@neoc/json\"? available: @neoc/json\n\tno file './jsn.luau'";
        // as it reaches the top through the callbacks of a module that requires it
        let err = failed_require(
            failed_require(
                mlua::Error::RuntimeError(raw.to_owned()),
                "stack traceback:\n\t[C]: in ?\n\tt.lua:2: in function <t.lua:1>\n\tmain.luau:1: in main chunk",
            ),
            "stack traceback:\n\tmain.luau:1: in main chunk",
        );
        let src = "local x = 1\nrequire(\"jsn\")\n";
        let neoc = extract_require_error(&err, src, "t.lua", &|_| None).expect("should classify");
        let NeocError::ModuleNotFound {
            message,
            suggestion,
            span,
            ..
        } = neoc
        else {
            panic!("expected ModuleNotFound");
        };
        assert_eq!(message, "module 'jsn' not found");
        let help = suggestion.expect("help present");
        assert!(help.contains(r#"did you mean "@neoc/json"?"#));
        assert!(help.contains("available: @neoc/json\n"));
        assert!(help.contains("tried:\n  no file './jsn.luau'"));
        assert_eq!(
            &src[span.offset()..span.offset() + span.len()],
            r#"require("jsn")"#
        );
    }

    #[test]
    fn a_name_below_a_mount_that_is_no_module_there_is_a_module_not_found() {
        let raw = "require: unknown module \"@neoc/jsn\" — did you mean \"@neoc/json\"? available: @neoc/base64, \
                   @neoc/json";
        let err = failed_require(
            mlua::Error::external(raw),
            "stack traceback:\n\t[C]: in function 'proxyrequire'\n\t__mlua_require:22: in function \
             <__mlua_require:11>\n\t./t.luau:2: in main chunk",
        );
        let src = "local x = 1\nlocal json = require(\"@neoc/jsn\")\n";
        let Some(NeocError::ModuleNotFound {
            message,
            suggestion,
            span,
            ..
        }) = extract_require_error(&err, src, "./t.luau", &|_| None)
        else {
            panic!("expected ModuleNotFound");
        };
        assert_eq!(message, "module '@neoc/jsn' not found");
        assert_eq!(
            suggestion.as_deref(),
            Some("did you mean \"@neoc/json\"?\navailable: @neoc/base64, @neoc/json")
        );
        assert_eq!(
            &src[span.offset()..span.offset() + span.len()],
            r#"require("@neoc/jsn")"#
        );
        // a quote the name cannot end at is no unknown-module message
        let unended = failed_require(
            mlua::Error::external("require: unknown module \"@neoc/jsn"),
            "stack traceback:",
        );
        assert!(extract_require_error(&unended, src, "./t.luau", &|_| None).is_none());
    }

    #[test]
    fn a_former_built_in_name_is_told_its_new_name() {
        let raw = "module 'std:fs' not found:\n\tno field package.preload['std:fs'] — std:fs is now @neoc/fs";
        let err = failed_require(
            mlua::Error::RuntimeError(raw.to_owned()),
            "stack traceback:\n\t[C]: in ?",
        );
        let neoc = extract_require_error(&err, "require(\"std:fs\")\n", "t.lua", &|_| None)
            .expect("classified");
        let NeocError::ModuleNotFound { suggestion, .. } = neoc else {
            panic!("expected ModuleNotFound");
        };
        assert_eq!(suggestion.as_deref(), Some("std:fs is now @neoc/fs"));
        assert_eq!(renamed_in("no rename here"), None);
        assert_eq!(
            renamed_in("lib:json is now @neoc/json").as_deref(),
            Some("lib:json is now @neoc/json")
        );
        let NeocError::UnknownAllowed { message, help } = unknown_allowed("std:fs", "--allow", &[])
        else {
            panic!("expected UnknownAllowed");
        };
        assert_eq!(message, r#"unknown module "std:fs" in --allow"#);
        assert_eq!(help.as_deref(), Some("std:fs is now @neoc/fs"));
    }
}
