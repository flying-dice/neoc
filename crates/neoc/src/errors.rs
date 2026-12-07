use miette::Diagnostic;
use neoc_vm::modules::{Hint, NotFound};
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
        hint_lines(&neoc_vm::modules::closest(name, known))
    };
    NeocError::UnknownAllowed {
        message: format!("unknown module {name:?} in {origin}"),
        help: (!help.is_empty()).then(|| help.join("\n")),
    }
}

/// A hint as lines of help: what was meant, and `available: ...`.
fn hint_lines(hint: &Hint) -> Vec<String> {
    let available = hint
        .available
        .as_ref()
        .map(|list| format!("available: {list}"));
    hint.meant.iter().cloned().chain(available).collect()
}

/// The error `require` raises when it found no module ([`NotFound`]), as a diagnostic at the `require` (in the file
/// it is in), with what was meant and the places looked, in the order looked. It is told by its type, through the
/// `require` callbacks that carried it to the top (or rethrown as it is, `error(err)`); a script's own error that only
/// quotes one (`error("no backend: " .. tostring(err))`) is the script's and keeps its report, and so is a loader's
/// that raises, which is that loader's failure, not a search that found nothing.
pub fn extract_require_error(
    error: &mlua::Error,
    source: &str,
    path: &str,
    files: &dyn Fn(&str) -> Option<String>,
) -> Option<NeocError> {
    let not_found = error.downcast_ref::<NotFound>()?;
    let mut help_parts = hint_lines(&not_found.hint);
    if !not_found.tried.is_empty() {
        help_parts.push(format!("tried:\n  {}", not_found.tried.join("\n  ")));
    }
    let help = (!help_parts.is_empty()).then(|| help_parts.join("\n"));

    let msg = format!("{error}");
    let place = position(&msg);
    let (path, source) = framed(place.map(|(chunk, _)| chunk), path, source, files);
    Some(NeocError::ModuleNotFound {
        message: format!("module '{}' not found", not_found.name),
        suggestion: help,
        span: place.map_or((0, 0).into(), |(_, line)| require_span_at(&source, line)),
        src: miette::NamedSource::new(path, source),
    })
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

    /// The error a `require` that failed raises, as it reaches the script's top: what was raised, through the callback
    /// that raised it.
    fn failed_require(cause: mlua::Error, traceback: &str) -> mlua::Error {
        mlua::Error::CallbackError {
            traceback: traceback.to_owned(),
            cause: std::sync::Arc::new(cause),
        }
    }

    /// What `package.loaders` raise when every loader said why not.
    fn searched(name: &str, hint: Hint, tried: &[&str]) -> mlua::Error {
        let tried = tried.iter().map(|line| (*line).to_owned()).collect();
        mlua::Error::external(NotFound::searched(name, hint, tried, String::new()))
    }

    #[test]
    fn only_a_search_that_found_nothing_is_a_module_not_found() {
        let err = mlua::Error::external("totally unrelated boom");
        assert!(extract_require_error(&err, "src", "p", &|_| None).is_none());
        let other = failed_require(mlua::Error::external("boom"), "stack traceback:");
        assert!(extract_require_error(&other, "src", "p", &|_| None).is_none());
        // a loader that raises is that loader's failure, whatever it says
        let raised = failed_require(
            mlua::Error::RuntimeError(
                "module 'plugin_thing' not found: registry unavailable".to_owned(),
            ),
            "stack traceback:\n\t./t.luau:2: in main chunk",
        );
        assert!(extract_require_error(&raised, "", "./t.luau", &|_| None).is_none());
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
    }

    #[test]
    fn a_module_not_found_shows_what_was_meant_and_every_place_tried_in_order() {
        let hint = Hint {
            meant: Some(r#"did you mean "@neoc/json"?"#.to_owned()),
            available: Some("@neoc/json".to_owned()),
        };
        // a loader of the script's own said two things first, one of them a `no field` line of its own
        let tried = [
            "no matching plugin",
            "no field 'jsn' in the workspace registry",
            "no file './jsn.luau'",
        ];
        // as it reaches the top through the callbacks of a module that requires it
        let err = failed_require(
            failed_require(
                searched("jsn", hint, &tried),
                "stack traceback:\n\t[C]: in ?\n\tt.lua:2: in function <t.lua:1>\n\tmain.luau:1: in main chunk",
            ),
            "stack traceback:\n\tmain.luau:1: in main chunk",
        );
        let src = "local x = 1\nrequire(\"jsn\")\n";
        let Some(NeocError::ModuleNotFound {
            message,
            suggestion,
            span,
            ..
        }) = extract_require_error(&err, src, "t.lua", &|_| None)
        else {
            panic!("expected ModuleNotFound");
        };
        assert_eq!(message, "module 'jsn' not found");
        assert_eq!(
            suggestion.as_deref(),
            Some(
                "did you mean \"@neoc/json\"?\navailable: @neoc/json\ntried:\n  no matching plugin\n  \
                 no field 'jsn' in the workspace registry\n  no file './jsn.luau'"
            )
        );
        assert_eq!(
            &src[span.offset()..span.offset() + span.len()],
            r#"require("jsn")"#
        );
        // with nothing to say, there is no help
        let bare = failed_require(searched("x", Hint::default(), &[]), "stack traceback:");
        let Some(NeocError::ModuleNotFound { suggestion, .. }) =
            extract_require_error(&bare, "", "t.lua", &|_| None)
        else {
            panic!("expected ModuleNotFound");
        };
        assert_eq!(suggestion, None);
    }

    #[test]
    fn a_name_below_a_mount_that_is_no_module_there_is_a_module_not_found() {
        let err = failed_require(
            neoc_vm::modules::unknown_module("@neoc/jsn", &["@neoc/json", "@neoc/base64"]),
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
    }

    #[test]
    fn a_former_built_in_name_is_told_its_new_name() {
        let hint = Hint {
            meant: Some("std:fs is now @neoc/fs".to_owned()),
            available: None,
        };
        let err = failed_require(
            searched("std:fs", hint, &[]),
            "stack traceback:\n\t[C]: in ?",
        );
        let neoc = extract_require_error(&err, "require(\"std:fs\")\n", "t.lua", &|_| None)
            .expect("classified");
        let NeocError::ModuleNotFound { suggestion, .. } = neoc else {
            panic!("expected ModuleNotFound");
        };
        assert_eq!(suggestion.as_deref(), Some("std:fs is now @neoc/fs"));
        let NeocError::UnknownAllowed { message, help } = unknown_allowed("std:fs", "--allow", &[])
        else {
            panic!("expected UnknownAllowed");
        };
        assert_eq!(message, r#"unknown module "std:fs" in --allow"#);
        assert_eq!(help.as_deref(), Some("std:fs is now @neoc/fs"));
    }
}
