//! An error a script did not catch, written as Lute writes it (`Runtime::reportError`): the message, `stacktrace:`, then
//! one line per frame as Luau's `lua_debugtrace` gives them (`[C] function error`, `./main.luau:2 function fail`), and
//! never the engine's own frames.
//!
//! The engine runs some Luau of its own between a script's frames: the `require` that may wait (`__neoc_require`,
//! mlua's `__mlua_require`), the wrapper that raises a native function's error as a string (`lute`) and a few more
//! ([`INTERNAL`]). Lute has a C function in each of
//! those places, or nothing, so each run of them is written as the C function Lute has there (`[C] function require`),
//! or left out.
//!
//! The frames come from mlua's stack traceback (`luaL_traceback`'s format), which mlua appends to the message of an
//! error a thread raised ([`lute_report`]), or from the stack itself while an error is being raised
//! ([`module_trace`]: what Lute's `require` adds to the message of a module that raised).

use mlua::{Function, Lua, Table, Thread, Value};

/// Where the engine's `require` keeps, for each thread, what the last module load it raised to that thread failed
/// with: out of a script's reach, a weak-keyed table in the registry, the thread to a record of the table that load
/// raised (`value`, held weakly) and the frames of the modules that raised it (`trace`, [`module_error`]) ([`kept`]).
const KEPT: &str = "__neoc_module_traces";

/// Where the engine keeps the one function its `require` raises every error through (`FAIL` in the `package` module,
/// [`raiser`]), out of a script's reach.
const RAISER: &str = "__neoc_require_raiser";

/// Where the engine keeps Luau's own `debug.info`, as it was when its `require` was first made ([`raiser`]), out of a
/// script's reach: what reads a dead thread's frames ([`thread_failed`]).
const FRAME_INFO: &str = "__neoc_frame_info";

/// What Lute has where the engine runs Luau of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StandsFor {
    /// Nothing: the frames are left out.
    Nothing,
    /// A native function whose name is not known here (`[C]`).
    Unnamed,
    /// The native function of that name (`[C] function require`).
    Named(&'static str),
}

/// The engine's own chunks, by the name a stack trace gives them, and what Lute has in their place.
const INTERNAL: &[(&str, StandsFor)] = &[
    ("__neoc_require", StandsFor::Named("require")),
    ("__mlua_require", StandsFor::Named("require")),
    ("assert", StandsFor::Named("assert")),
    ("coroutine.close", StandsFor::Named("close")),
    ("lute", StandsFor::Unnamed),
    ("__mlua_async_poll", StandsFor::Unnamed),
    ("__mlua_bind", StandsFor::Nothing),
    ("task.deferSelf", StandsFor::Nothing),
    ("websocket", StandsFor::Nothing),
    ("serve", StandsFor::Nothing),
    ("NeoCloud require", StandsFor::Nothing),
];

/// Lute's `lua_debugtrace` lists at most this many frames from each end of a deeper stack.
const ENDS: usize = 10;

/// One frame of a stack.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Frame {
    /// The chunk's printable name (`./main.luau`, `[C]`, `__neoc_require`).
    place: String,
    /// The line it is running, when known.
    line: Option<usize>,
    /// The function's name, when it has one.
    name: Option<String>,
}

impl Frame {
    fn native(&self) -> bool {
        self.place == "[C]"
    }

    /// What Lute has in place of this frame, when it is one of the engine's own.
    fn internal(&self) -> Option<StandsFor> {
        INTERNAL.iter().find(|(chunk, _)| *chunk == self.place).map(|(_, stands_for)| *stands_for)
    }

    /// The frame as `lua_debugtrace` writes it.
    fn line_text(&self) -> String {
        let mut text = self.place.clone();
        if let Some(line) = self.line.filter(|line| *line > 0) {
            text.push(':');
            text.push_str(&line.to_string());
        }
        if let Some(name) = &self.name {
            text.push_str(" function ");
            text.push_str(name);
        }
        text
    }
}

/// A frame's line of mlua's traceback (`\t./main.luau:2: in function 'fail'`, `\t[C]: in ?`), or how many levels it
/// skipped (`\t...\t(skipping 4 levels)`).
enum Parsed {
    Frame(Frame),
    Skipped(usize),
}

fn parse_line(line: &str) -> Option<Parsed> {
    let line = line.strip_prefix('\t')?;
    if let Some(rest) = line.strip_prefix("...\t(skipping ") {
        return rest.split(' ').next().and_then(|count| count.parse().ok()).map(Parsed::Skipped);
    }
    let (place, function) = line.split_once(": in ")?;
    let (place, line) = match place.rsplit_once(':') {
        Some((place, number)) if number.parse::<usize>().is_ok() => (place, number.parse().ok()),
        _ => (place, None),
    };
    // a name mlua found by looking through the loaded modules (`string.format`) is not one Luau gives the function
    let name = function
        .strip_prefix("function '")
        .and_then(|name| name.strip_suffix('\''))
        .filter(|name| !name.contains(['.', ':']))
        .map(str::to_owned);
    Some(Parsed::Frame(Frame { place: place.to_owned(), line, name }))
}

/// The message and the frames of an mlua error: the traceback mlua appended to a string error, or a callback error's.
/// A run's error that carries a module's frames ([`ModuleFailure`]) is read as the error it carries. Context a caller
/// wrapped around any error (`mlua::ErrorContext`) comes first, a line each, as mlua writes it, and the error inside
/// is read as it would be on its own, so its frames are still listed.
fn split(error: &mlua::Error) -> (String, Vec<Parsed>) {
    if let mlua::Error::WithContext { context, cause } = error {
        // a native function's failure keeps only its outermost traceback in Lute's format, so with context it is
        // written whole, as mlua writes it (every callback's traceback), as the base wrote any error with context
        if holds_callback(cause) {
            return (error.to_string(), Vec::new());
        }
        let (message, frames) = split(cause);
        return (format!("{context}\n{message}"), frames);
    }
    let (message, traceback) = match carried(error) {
        mlua::Error::RuntimeError(text) => match text.rfind("\nstack traceback:\n") {
            Some(at) => (text[..at].to_owned(), text[at + 1..].to_owned()),
            None => match text.strip_prefix("stack traceback:\n") {
                Some(traceback) => (String::new(), format!("stack traceback:\n{traceback}")),
                None => (text.clone(), String::new()),
            },
        },
        mlua::Error::CallbackError { traceback, cause } => {
            let mut root = cause;
            while let mlua::Error::CallbackError { cause, .. } = &**root {
                root = cause;
            }
            let message = match carried(root) {
                mlua::Error::RuntimeError(text) => text.clone(),
                other => other.to_string(),
            };
            (message, traceback.clone())
        }
        other => (other.to_string(), String::new()),
    };
    let frames = traceback.lines().skip(1).filter_map(parse_line).collect();
    (message, frames)
}

/// Whether `error` is, or wraps (in context or a [`ModuleFailure`]), a native function's failure (mlua's
/// `CallbackError`).
fn holds_callback(error: &mlua::Error) -> bool {
    match carried(error) {
        mlua::Error::CallbackError { .. } => true,
        mlua::Error::WithContext { cause, .. } => holds_callback(cause),
        _ => false,
    }
}

/// The error a [`ModuleFailure`] carries, when `error` is one; otherwise `error`.
fn carried(error: &mlua::Error) -> &mlua::Error {
    match error {
        mlua::Error::ExternalError(external) => {
            external.downcast_ref::<ModuleFailure>().map_or(error, |failure| &failure.error)
        }
        other => other,
    }
}

/// The frames as Lute lists them: each run of the engine's own frames (and the native functions they call) written as
/// the C function Lute has there, or left out; at most [`ENDS`] frames from each end of a deeper stack. `skipped` is how
/// many frames the trace left out already.
fn lute_lines(frames: &[Frame], skipped: usize) -> Vec<String> {
    let mut out: Vec<Frame> = Vec::new();
    let mut index = 0;
    while let Some(frame) = frames.get(index) {
        if frame.internal().is_none() {
            out.push(frame.clone());
            index += 1;
            continue;
        }
        // the native functions this run called are its own
        while out.last().is_some_and(Frame::native) {
            out.pop();
        }
        // the run: the engine's frames, and native functions that one of them calls
        let mut stands_for = StandsFor::Nothing;
        while let Some(frame) = frames.get(index) {
            match frame.internal() {
                Some(this) => {
                    // `require` names the run whatever else is in it
                    if stands_for != StandsFor::Named("require") && this != StandsFor::Nothing {
                        stands_for = this;
                    }
                    index += 1;
                }
                None if frame.native()
                    && frames[index..]
                        .iter()
                        .find(|next| !next.native())
                        .is_some_and(|next| next.internal().is_some()) =>
                {
                    index += 1;
                }
                None => break,
            }
        }
        let name = match stands_for {
            StandsFor::Nothing => continue,
            StandsFor::Unnamed => None,
            StandsFor::Named(name) => Some(name.to_owned()),
        };
        out.push(Frame { place: "[C]".to_owned(), line: None, name });
    }
    let total = out.len() + skipped;
    let lines: Vec<String> = out.iter().map(Frame::line_text).collect();
    if total <= 2 * ENDS || lines.len() < 2 * ENDS {
        return lines;
    }
    let mut kept: Vec<String> = lines[..ENDS].to_vec();
    kept.push(format!("... (+{} frames)", total - 2 * ENDS));
    kept.extend_from_slice(&lines[lines.len() - ENDS..]);
    kept
}

/// An error the script did not catch, as Lute's `Runtime::reportError` writes it to stderr: the message (empty when
/// the error is not a string), `stacktrace:`, and one line per frame, each ending its line. A caller that prints it
/// with `eprintln!` ends it with the empty line Lute's reporter leaves.
///
/// When a run's main thread did not catch a table that a module's top level raised and `require` passed through
/// ([`module_error`]), the run's error carries the frames of the modules that raised it ([`ModuleFailure`]): they
/// follow the message (the table's `tostring`), innermost first, as a string error's do, also when a caller wrapped
/// context around it: the message is then the whole error, context and all, as for any other error.
#[must_use]
pub fn lute_report(error: &mlua::Error) -> String {
    let frames = error.downcast_ref::<ModuleFailure>().map(|failure| format!("\n{}", failure.frames));
    write_report(error, frames.as_deref().unwrap_or(""))
}

/// The error a run's main thread raised and did not catch, when it was a table a module raised and the engine's
/// `require` passed through: that error, as mlua made it, and the frames of the modules that raised it, set aside where
/// the thread died ([`thread_failed`]). It reads (`Display`) exactly as the error does, so a caller that writes or
/// matches the text sees what it would have seen; [`lute_report`] adds the frames.
#[derive(Debug, Clone)]
pub struct ModuleFailure {
    error: mlua::Error,
    frames: String,
}

impl ModuleFailure {
    /// The error the thread raised, as mlua made it.
    #[must_use]
    pub fn error(&self) -> &mlua::Error {
        &self.error
    }

    /// The frames of the modules that raised it, innermost first, each ending its line.
    #[must_use]
    pub fn frames(&self) -> &str {
        &self.frames
    }
}

impl std::fmt::Display for ModuleFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(formatter)
    }
}

impl std::error::Error for ModuleFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// The report of `error`, with `module_frames` (already ending their lines) between its message and `stacktrace:`.
fn write_report(error: &mlua::Error, module_frames: &str) -> String {
    let (message, parsed) = split(error);
    let mut frames = Vec::new();
    let mut skipped = 0;
    for entry in parsed {
        match entry {
            Parsed::Frame(frame) => frames.push(frame),
            Parsed::Skipped(count) => skipped += count,
        }
    }
    let mut report = format!("{message}{module_frames}\nstacktrace:\n");
    for line in lute_lines(&frames, skipped) {
        report.push_str(&line);
        report.push('\n');
    }
    report
}

/// While an error is being raised (in an `xpcall` handler), the frames from where it was raised to the top level of
/// the module running there, as Lute's `require` writes them after the message of a module that raised
/// (`lua_debugtrace` of the module's thread): `[C] function error\n./mod.luau:2\n`. `level` is where the handler
/// starts looking: the frame that raised. The module's top level is the frame the engine's `require` called through
/// `xpcall`: the frames from that `xpcall` on are the requiring code's, not the module's. (Without it, as in a test,
/// every frame is the module's.)
#[must_use]
pub fn module_trace(lua: &Lua, level: usize) -> String {
    let mut frames: Vec<Frame> = Vec::new();
    for level in level.. {
        let frame = lua.inspect_stack(level, |debug| {
            let source = debug.source();
            Frame {
                place: source.short_src.as_deref().unwrap_or("?").to_owned(),
                line: debug.current_line(),
                name: debug.names().name.map(std::borrow::Cow::into_owned),
            }
        });
        let Some(frame) = frame else { break };
        let required =
            frames.last().is_some_and(|last| last.native() && last.name.as_deref() == Some("xpcall"))
                && frame.internal() == Some(StandsFor::Named("require"));
        if required {
            frames.pop();
            break;
        }
        frames.push(frame);
    }
    let mut trace = String::new();
    for line in lute_lines(&frames, 0) {
        trace.push_str(&line);
        trace.push('\n');
    }
    trace
}

/// What the first line of a trace is when the error was raised by a nested `require` passing it on.
const FROM_REQUIRE: &str = "[C] function require\n";

/// The table the engine's `require` keeps its records in ([`KEPT`]), made the first time it is asked for.
///
/// # Errors
/// Fails when the engine cannot allocate the table or reach its registry.
pub(crate) fn kept(lua: &Lua) -> mlua::Result<Table> {
    if let Some(kept) = lua.named_registry_value::<Option<Table>>(KEPT)? {
        return Ok(kept);
    }
    let kept = lua.create_table()?;
    let weak = lua.create_table()?;
    weak.raw_set("__mode", "k")?;
    kept.set_metatable(Some(weak))?;
    lua.set_named_registry_value(KEPT, kept.clone())?;
    Ok(kept)
}

/// The one function the engine's `require` raises every error through (`FAIL` in the `package` module), which records
/// what it raises for the thread first ([`kept`]): made by `make` the first time `require` is installed in `lua`, and
/// the same function on every later install, so a `require` made before a reinstall still raises through the function
/// [`thread_failed`] knows. The first install also keeps Luau's own `debug.info`, as it is then, before any script
/// runs, to read a dead thread's frames with: only the native function of that name, never one a script could have
/// put there; with none (an embedder that left `debug` out), no frames are ever set aside.
///
/// # Errors
/// What `make` fails with, or the engine cannot reach its registry.
pub(crate) fn raiser(lua: &Lua, make: impl FnOnce() -> mlua::Result<Function>) -> mlua::Result<Function> {
    if let Some(raiser) = lua.named_registry_value::<Option<Function>>(RAISER)? {
        return Ok(raiser);
    }
    let raiser = make()?;
    lua.set_named_registry_value(FRAME_INFO, frame_info(lua)?)?;
    lua.set_named_registry_value(RAISER, &raiser)?;
    Ok(raiser)
}

/// Luau's own `debug.info` in `lua`'s built-ins, if it is there: the native function of that name, read as plain values
/// so that a `debug` of any other shape (missing, `false`, a table whose `info` is not a function) is simply no frame
/// reader.
fn frame_info(lua: &Lua) -> mlua::Result<Option<Function>> {
    let Value::Table(debug) = crate::engine::built_ins(lua)?.raw_get::<Value>("debug")? else {
        return Ok(None);
    };
    let Value::Function(info) = debug.raw_get::<Value>("info")? else {
        return Ok(None);
    };
    let about = info.info();
    Ok((about.what == "C" && about.name.as_deref() == Some("info")).then_some(info))
}

/// `thread`, the main thread of a run, raised `error` and did not catch it: when it raised it from the engine's
/// `require` ([`raiser`]) a table the load that failed kept frames for ([`kept`]), the run's error is `error` carrying
/// those frames ([`ModuleFailure`], which reads exactly as `error` does); otherwise it is `error` as it is.
///
/// mlua hands the host only the text of the error a thread raised (its `tostring` and a traceback), never the value,
/// but the dead thread still holds its frames: when the function at its level 1 (level 0 is `error`) is the engine's
/// own raising function, by identity, the thread died of the very raise that wrote its record just before. That is
/// proof a script cannot forge, as it could a chunk's or a function's name, and it needs no debug information: a
/// thread that caught the failure and raised anything else gets no module frames. When the engine cannot read the
/// thread or reach its registry, the error goes as it is.
pub(crate) fn thread_failed(lua: &Lua, thread: &Thread, error: mlua::Error) -> mlua::Error {
    let frames = raised_by_require(lua, thread)
        .and_then(|raised| {
            if !raised {
                return Ok(None);
            }
            match kept(lua)?.raw_get::<Option<Table>>(thread)? {
                Some(record) => record.raw_get::<Option<String>>("trace"),
                None => Ok(None),
            }
        })
        .unwrap_or(None);
    match frames {
        Some(frames) => mlua::Error::external(ModuleFailure { error, frames }),
        None => error,
    }
}

/// Whether the dead `thread` raised its error from the engine's `require`: the function at its level 1 is the one
/// [`raiser`] made, read with the `debug.info` it kept.
fn raised_by_require(lua: &Lua, thread: &Thread) -> mlua::Result<bool> {
    let (Some(raiser), Some(info)) = (
        lua.named_registry_value::<Option<Function>>(RAISER)?,
        lua.named_registry_value::<Option<Function>>(FRAME_INFO)?,
    ) else {
        return Ok(false);
    };
    let level_one: Value = info.call((thread, 1, "f"))?;
    Ok(level_one == Value::Function(raiser))
}

/// The frames kept with a table the engine's `require` raised to this thread, when `error` is that very table
/// (`passed_on`'s `value`) and it reached here by not being caught where `require` raised it (`trace`, the frames from
/// where it was raised, starts with the engine's `require`).
fn passed_on_frames(trace: &str, error: &Value, passed_on: Option<Table>) -> mlua::Result<Option<String>> {
    match passed_on {
        Some(inner) if trace.starts_with(FROM_REQUIRE) && inner.raw_get::<Value>("value")? == *error => {
            inner.raw_get("trace")
        }
        _ => Ok(None),
    }
}

/// The handler of a module found by name, called by the one the engine's `require` gives `xpcall` (so level 2 is what
/// raised): its error is left as it is, and when it is a table a `require` of the module raised and nothing caught
/// ([`module_error`]'s `passed_on`), the frames kept with that table come back, for the `require` to keep with this
/// load. A module found by name adds no frames of its own, as for a string error.
///
/// # Errors
/// Fails when `passed_on` is not a record.
pub fn passed_on(lua: &Lua, (error, passed_on): (Value, Option<Table>)) -> mlua::Result<Option<String>> {
    if !error.is_table() {
        return Ok(None);
    }
    // level 0 is this function, 1 the handler of the engine's `require`, 2 what raised
    passed_on_frames(&module_trace(lua, 2), &error, passed_on)
}

/// The handler of a module's top level, called by the one the engine's `require` gives `xpcall` (so level 2 is what
/// raised): a message that is a string (or a number) gets the module's frames after it ([`module_trace`]), as Lute's
/// `require` adds them; an error the host raised (a refused module, which the command line renders with its call site
/// and fix) is left as it is, and so is a table, so a typed error (`{ kind = "not_found", ... }`,
/// [decision 034](../../neoc/requirements/decisions/034-neoc-modules-keep-fd-builds-error-model.md)) reaches the
/// `pcall` around `require` as the very table the module raised. That is a known difference from Lute v1.0.0, which
/// turns every non-string error into `unknown error while running module` and loses the value; any other value (a
/// boolean, nil, a function, a thread, userdata) carries nothing a script can read back, so it keeps Lute's wording and
/// the frames.
///
/// For a table, the module's frames come back second, for the `require` to keep with this load ([`kept`]), never in
/// the table. `passed_on` is the record of what the engine's `require` last raised to this thread: when the module
/// raised that same table by not catching a `require` of its own, the inner modules' frames come first, as Lute orders
/// them.
///
/// # Errors
/// Fails when the engine cannot allocate the string, or `passed_on` is not a record.
pub fn module_error(
    lua: &Lua,
    (error, passed_on): (Value, Option<Table>),
) -> mlua::Result<(Value, Option<String>)> {
    if let Value::Error(_) = error {
        return Ok((error, None));
    }
    // level 0 is this function, 1 the handler of the engine's `require`, 2 what raised
    let trace = module_trace(lua, 2);
    if error.is_table() {
        let inner = passed_on_frames(&trace, &error, passed_on)?.unwrap_or_default();
        return Ok((error, Some(inner + &trace)));
    }
    let message = match &error {
        Value::String(text) => text.to_string_lossy(),
        Value::Integer(_) | Value::Number(_) => {
            lua.coerce_string(error.clone())?.map_or_else(String::new, |text| text.to_string_lossy())
        }
        _ => "unknown error while running module\n".to_owned(),
    };
    Ok((Value::String(lua.create_string(message + &trace)?), None))
}

#[cfg(test)]
mod tests {
    use super::{ModuleFailure, lute_report, module_error};

    fn report(text: &str) -> String {
        lute_report(&mlua::Error::RuntimeError(text.to_owned()))
    }

    #[test]
    fn an_uncaught_error_reads_as_lutes() {
        let raw = "./main.luau:2: boom\nstack traceback:\n\t[C]: in function 'error'\n\t./main.luau:2: in function \
                   <./main.luau:1>";
        assert_eq!(report(raw), "./main.luau:2: boom\nstacktrace:\n[C] function error\n./main.luau:2\n");
    }

    #[test]
    fn the_engines_require_is_lutes_c_function() {
        let raw = "./mod.luau:2: top\nstack traceback:\n\t[C]: in function 'error'\n\t__neoc_require:24: in function \
                   'settle'\n\t__neoc_require:71: in function 'once'\n\t__neoc_require:75: in function \
                   <__neoc_require:74>\n\t__mlua_require:31: in function <__mlua_require:11>\n\t[C]: in ?\n\t\
                   __neoc_require:9: in function <__neoc_require:6>\n\t./main.luau:2: in function <./main.luau:1>";
        assert_eq!(report(raw), "./mod.luau:2: top\nstacktrace:\n[C] function require\n./main.luau:2\n");
    }

    #[test]
    fn a_native_functions_raising_wrapper_is_a_c_function() {
        let raw = "no such file\nstack traceback:\n\t[C]: in function 'error'\n\tlute:7: in function 'finish'\n\t\
                   lute:11: in function <lute:10>\n\t./main.luau:3: in function 'go'\n\t[C]: in function 'pcall'\n\t\
                   ./main.luau:5: in function <./main.luau:1>";
        assert_eq!(
            report(raw),
            "no such file\nstacktrace:\n[C]\n./main.luau:3 function go\n[C] function pcall\n./main.luau:5\n"
        );
    }

    #[test]
    fn a_found_name_with_a_dot_is_not_the_functions() {
        let raw = "x\nstack traceback:\n\t[C]: in function 'string.rep'\n\t./a.luau: in ?";
        assert_eq!(report(raw), "x\nstacktrace:\n[C]\n./a.luau\n");
    }

    #[test]
    fn a_deep_stack_keeps_ten_frames_at_each_end() {
        let frame = |line: usize| format!("\t./a.luau:{line}: in function 'f'");
        let mut raw = vec!["deep".to_owned(), "stack traceback:".to_owned()];
        raw.extend((1..=10).map(frame));
        raw.push("\t...\t(skipping 5 levels)".to_owned());
        raw.extend((21..=30).map(frame));
        let raw = raw.join("\n");
        let lines: Vec<String> = report(&raw).lines().map(str::to_owned).collect();
        assert_eq!(lines.len(), 2 + 21);
        assert_eq!(lines[12], "... (+5 frames)");
        assert_eq!(lines[13], "./a.luau:21 function f");
    }

    /// A Rust callback's error is its root cause, with the callback's traceback; a traceback with no message (an
    /// error value that is not a string) has an empty message; a stack mlua cut short but whose frames are few after
    /// the engine's are taken out lists them all.
    #[test]
    fn every_shape_of_error_reads_as_lutes() {
        let cause = std::sync::Arc::new(mlua::Error::RuntimeError("deep cause".to_owned()));
        let inner = mlua::Error::CallbackError { traceback: String::new(), cause };
        let error = mlua::Error::CallbackError {
            traceback: "stack traceback:\n\t[C]: in ?\n\t./main.luau:3: in function <./main.luau:1>"
                .to_owned(),
            cause: std::sync::Arc::new(inner),
        };
        assert_eq!(lute_report(&error), "deep cause\nstacktrace:\n[C]\n./main.luau:3\n");
        let external = mlua::Error::CallbackError {
            traceback: String::new(),
            cause: std::sync::Arc::new(mlua::Error::MemoryError("no room".to_owned())),
        };
        assert_eq!(lute_report(&external), "memory error: no room\nstacktrace:\n");
        assert_eq!(report("stack traceback:\n\t./a.luau:1: in ?"), "\nstacktrace:\n./a.luau:1\n");
        let few = "x\nstack traceback:\n\t./a.luau:1: in ?\n\t...\t(skipping 30 levels)\n\t./a.luau:9: in ?\n\t\
                   ...\t(skipping many levels)";
        assert_eq!(report(few), "x\nstacktrace:\n./a.luau:1\n./a.luau:9\n");
        // context an embedder adds comes first, a line each, and the frames inside are still listed
        let raw = "./main.luau:2: boom\nstack traceback:\n\t[C]: in function 'error'\n\t./main.luau:2: in ?";
        let plain = mlua::Error::RuntimeError(raw.to_owned());
        let wrapped = mlua::ErrorContext::context(plain.clone(), "job 7");
        assert_eq!(lute_report(&wrapped), format!("job 7\n{}", lute_report(&plain)));
        let nested = mlua::Error::WithContext {
            context: "job 7".to_owned(),
            cause: std::sync::Arc::new(mlua::ErrorContext::context(plain.clone(), "step 2")),
        };
        assert_eq!(lute_report(&nested), format!("job 7\nstep 2\n{}", lute_report(&plain)));
        assert_eq!(
            lute_report(&plain),
            "./main.luau:2: boom\nstacktrace:\n[C] function error\n./main.luau:2\n"
        );
    }

    /// A known limit, as before PR 20: a native function that fails inside Luau another native function called is
    /// reported with the outermost callback's traceback, so the Luau line it failed at is not listed; with context it is
    /// written whole, as the base wrote it, so that line is there. Called on a coroutine of its own, the caller's line
    /// is listed.
    #[test]
    fn a_nested_native_failure_is_reported_with_the_outermost_traceback() -> mlua::Result<()> {
        let lua = mlua::Lua::new();
        let globals = lua.globals();
        let inner =
            lua.create_function(|_, ()| -> mlua::Result<()> { Err(mlua::Error::runtime("inner failed")) })?;
        globals.set("inner", inner)?;
        globals.set("middle", lua.load("\n\ninner()").set_name("@./middle.luau").into_function()?)?;
        let outer =
            lua.create_function(|lua, ()| lua.globals().get::<mlua::Function>("middle")?.call::<()>(()))?;
        globals.set("outer", outer)?;
        let main = lua.load("outer()").set_name("@./main.luau").into_function()?;
        let error = main.call::<()>(()).err().ok_or_else(|| mlua::Error::runtime("it did not fail"))?;
        let report = lute_report(&error);
        assert_eq!(report, "inner failed\nstacktrace:\n[C] function outer\n./main.luau:1\n");
        // with context it is written whole, as mlua writes it and as the base wrote it, every traceback included
        let with_context = mlua::ErrorContext::context(error.clone(), "job 7");
        let report = lute_report(&with_context);
        assert_eq!(report, format!("{with_context}\nstacktrace:\n"));
        assert!(report.starts_with("job 7\n") && report.contains("./middle.luau:3"), "{report}");
        let nested = mlua::Error::WithContext {
            context: "job 7".to_owned(),
            cause: std::sync::Arc::new(mlua::ErrorContext::context(error, "step 2")),
        };
        assert_eq!(lute_report(&nested), format!("{nested}\nstacktrace:\n"));
        // on a coroutine of its own (as `in_scope` runs its body): the caller's line is listed
        let on_its_own = lua.create_function(|lua, ()| {
            lua.create_thread(lua.globals().get::<mlua::Function>("middle")?)?.resume::<()>(())
        })?;
        globals.set("on_its_own", on_its_own)?;
        let main = lua.load("\non_its_own()").set_name("@./main.luau").into_function()?;
        let error = main.call::<()>(()).err().ok_or_else(|| mlua::Error::runtime("it did not fail"))?;
        assert_eq!(
            lute_report(&error),
            "inner failed\nstacktrace:\n[C] function on_its_own\n./main.luau:2\n"
        );
        Ok(())
    }

    /// The other runs of the engine's frames: `assert`, a coroutine's `close`, and ones Lute has nothing for.
    #[test]
    fn each_run_of_the_engines_frames_is_what_lute_has_there() {
        let raw = "x\nstack traceback:\n\t[C]: in function 'error'\n\tassert:3: in function <assert:1>\n\t./a.luau:2: in \
                   ?\n\tcoroutine.close:1: in ?\n\t./a.luau:4: in ?\n\ttask.deferSelf:1: in ?\n\t./a.luau:6: in ?";
        assert_eq!(
            report(raw),
            "x\nstacktrace:\n[C] function assert\n./a.luau:2\n[C] function close\n./a.luau:4\n./a.luau:6\n"
        );
    }

    #[test]
    fn a_message_with_no_traceback_has_an_empty_one() {
        assert_eq!(report("plain"), "plain\nstacktrace:\n");
        assert_eq!(
            lute_report(&mlua::Error::MemoryError("out".to_owned())),
            "memory error: out\nstacktrace:\n"
        );
    }

    /// The handler the engine's `require` gives `xpcall` for a module's top level, as `ONCE` makes it, over
    /// [`module_error`]: the global `passed_on` stands for what `require` last raised to the thread, and the frames
    /// kept for a table go in the global `trace`.
    fn require_handler(lua: &mlua::Lua) -> mlua::Result<mlua::Function> {
        lua.load(
            "local module_error = ...\nreturn function(e)\n    local value\n    value, trace = module_error(e, \
             passed_on)\n    return value\nend",
        )
        .set_name("=__neoc_require")
        .call(lua.create_function(module_error)?)
    }

    #[test]
    fn a_module_that_raises_gets_its_own_frames_after_the_message() -> mlua::Result<()> {
        let lua = mlua::Lua::new();
        let handler = require_handler(&lua)?;
        let module = lua
            .load("local function fail() error('top') end\nfail()")
            .set_name("@./mod.luau")
            .into_function()?;
        let boolean = lua.load("error(true)").set_name("@./t.luau").into_function()?;
        let number = lua.load("error(42, 0)").set_name("@./n.luau").into_function()?;
        let (_, message): (bool, String) =
            lua.globals().get::<mlua::Function>("xpcall")?.call((number, handler.clone()))?;
        assert_eq!(message, "42[C] function error\n./n.luau:1\n[C] function xpcall\n");
        let xpcall: mlua::Function = lua.globals().get("xpcall")?;
        let (_, message): (bool, String) = xpcall.call((module, handler.clone()))?;
        assert_eq!(
            message,
            "./mod.luau:1: top[C] function error\n./mod.luau:1 function fail\n./mod.luau:2\n[C] function xpcall\n"
        );
        let (_, message): (bool, String) = xpcall.call((boolean, handler))?;
        assert_eq!(
            message,
            "unknown error while running module\n[C] function error\n./t.luau:1\n[C] function xpcall\n"
        );
        Ok(())
    }

    /// A table a module raises (a typed error) reaches the requiring code as the same table, by identity, with nothing
    /// added; every other kind of value that is not a string or a number is Lute's `unknown error while running module`.
    #[test]
    fn a_table_is_left_as_it_was_raised() -> mlua::Result<()> {
        let lua = mlua::Lua::new();
        let typed = lua.create_table()?;
        typed.set("kind", "not_found")?;
        let xpcall: mlua::Function = lua.globals().get("xpcall")?;
        let handler = require_handler(&lua)?;
        lua.globals().set("typed", typed.clone())?;
        let raise = lua.load("error(typed)").set_name("@./t.luau").into_function()?;
        let (ok, raised): (bool, mlua::Value) = xpcall.call((raise, handler.clone()))?;
        assert!(!ok);
        let mlua::Value::Table(raised) = raised else { panic!("not a table: {raised:?}") };
        assert!(raised == typed, "not the same table");
        assert_eq!(raised.get::<String>("kind")?, "not_found");
        for (value, wording) in [
            ("nil", "nil"),
            ("false", "false"),
            ("print", "a function"),
            ("coroutine.create(print)", "a thread"),
        ] {
            let raise = lua.load(format!("error({value})")).set_name("@./t.luau").into_function()?;
            let (_, message): (bool, String) = xpcall.call((raise, handler.clone()))?;
            assert!(
                message.starts_with("unknown error while running module\n[C] function error\n"),
                "{wording}: {message}"
            );
        }
        Ok(())
    }

    /// The frames of the module that raised a table come back beside it, for the `require` to keep with the load, never
    /// in it: it is the same table with no new key, and the frames name the module's own line. When the module raised it
    /// by not catching a `require` that raised that same table (`passed_on`), the inner module's frames come first; a
    /// fresh raise of the table, or a `require` that raised another table, starts afresh.
    #[test]
    fn a_tables_module_frames_come_back_beside_it() -> mlua::Result<()> {
        let lua = mlua::Lua::new();
        let globals = lua.globals();
        let typed = lua.create_table()?;
        typed.set("kind", "not_found")?;
        globals.set("typed", typed.clone())?;
        let xpcall: mlua::Function = globals.get("xpcall")?;
        let handler = require_handler(&lua)?;
        let inner = lua.load("\nerror(typed)").set_name("@./inner.luau").into_function()?;
        let (_, raised): (bool, mlua::Table) = xpcall.call((inner, handler.clone()))?;
        assert!(raised == typed, "not the same table");
        assert_eq!(raised.pairs::<String, String>().count(), 1, "a key was added");
        let inner_trace: String = globals.get("trace")?;
        assert_eq!(inner_trace, "[C] function error\n./inner.luau:2\n[C] function xpcall\n");
        // the outer module's top level calls `require`, which raises what the inner module raised
        let passed_on = lua.create_table()?;
        passed_on.set("value", typed)?;
        passed_on.set("trace", inner_trace.as_str())?;
        globals.set("passed_on", passed_on)?;
        let rethrow = lua.load("error(typed, 0)").set_name("=__neoc_require").into_function()?;
        globals.set("rethrow", rethrow)?;
        let outer = lua.load("rethrow()").set_name("@./outer.luau").into_function()?;
        let _: (bool, mlua::Table) = xpcall.call((outer.clone(), handler.clone()))?;
        assert_eq!(
            globals.get::<String>("trace")?,
            format!("{inner_trace}[C] function require\n./outer.luau:1\n[C] function xpcall\n")
        );
        // a fresh raise of the table is its own
        let fresh = lua.load("error(typed)").set_name("@./fresh.luau").into_function()?;
        let _: (bool, mlua::Table) = xpcall.call((fresh, handler.clone()))?;
        assert_eq!(
            globals.get::<String>("trace")?,
            "[C] function error\n./fresh.luau:1\n[C] function xpcall\n"
        );
        // and a `require` that raised another table takes nothing from the record
        globals.set("typed", lua.create_table()?)?;
        let _: (bool, mlua::Table) = xpcall.call((outer, handler))?;
        assert_eq!(
            globals.get::<String>("trace")?,
            "[C] function require\n./outer.luau:1\n[C] function xpcall\n"
        );
        Ok(())
    }

    /// A thread that runs `body` and fails, with the engine's `require` raising through its own `fail`
    /// (`crate::package::FAIL`, the global `fail`), set aside as the scheduler sets aside a main thread that failed:
    /// the error.
    fn failed_thread(lua: &mlua::Lua, body: &str) -> mlua::Result<mlua::Error> {
        let fail = super::raiser(lua, || {
            lua.load(crate::package::FAIL)
                .set_name(crate::luau_require::REQUIRE_CHUNK)
                .call(super::kept(lua)?)
        })?;
        lua.globals().set("fail", fail)?;
        let thread: mlua::Thread = lua.load(format!("coroutine.create(function() {body} end)")).eval()?;
        let failed = thread.resume::<()>(()).err().ok_or_else(|| mlua::Error::runtime("it did not fail"))?;
        let failed = super::thread_failed(lua, &thread, failed);
        Ok(failed)
    }

    /// The report of an error a run's main thread did not catch adds the frames kept with the load whose failure it
    /// raised, after its message (the table's address, or what its `__tostring` gives, which runs once, when mlua
    /// writes the error). Any other error gets none: one with the same text that the thread raised after it caught the
    /// failure, the failure itself raised again by the thread, a string `require` raised, and an error of an engine that
    /// never ran a main thread.
    #[test]
    fn an_uncaught_table_from_a_module_names_the_module() -> mlua::Result<()> {
        let lua = mlua::Lua::new();
        let globals = lua.globals();
        globals.set("frames", "[C] function error\n./config.luau:3\n")?;
        let plain = lua.create_table()?;
        globals.set("plain", &plain)?;
        lua.load("formatted = 0\nnamed = setmetatable({}, { __tostring = function() formatted += 1 return 'config not found' end })")
            .exec()?;
        // a plain table's message is its address, which mlua writes as the platform's `%p` does (`0x` on Linux and
        // macOS, none on Windows), so only its prefix is compared; the frames after it are compared exactly
        for (raised, message) in [("plain", "table: "), ("named", "config not found")] {
            let error = failed_thread(&lua, &format!("fail(coroutine.running(), {raised}, frames)"))?;
            let report = lute_report(&error);
            let (first, rest) = report.split_once('\n').unwrap_or((&report, ""));
            assert!(first.starts_with(message) && (raised == "plain" || first == message), "{report}");
            assert!(rest.starts_with("[C] function error\n./config.luau:3\n\nstacktrace:\n"), "{report}");
        }
        assert_eq!(globals.get::<i64>("formatted")?, 1, "the __tostring ran again");
        for body in [
            "pcall(fail, coroutine.running(), named, frames) error('config not found', 0)",
            "local _, e = pcall(fail, coroutine.running(), plain, frames) error(e)",
            "fail(coroutine.running(), 'loop or previous error loading module')",
        ] {
            let error = failed_thread(&lua, body)?;
            assert!(error.downcast_ref::<ModuleFailure>().is_none(), "{body}");
        }
        // an engine with no `require` of its own has no raise to know, whatever its main thread died of
        let bare = mlua::Lua::new();
        let thread: mlua::Thread = bare.load("coroutine.create(function() error({}) end)").eval()?;
        let error = thread.resume::<()>(()).err().ok_or_else(|| mlua::Error::runtime("it did not fail"))?;
        let error = super::thread_failed(&bare, &thread, error);
        assert!(error.downcast_ref::<ModuleFailure>().is_none());
        Ok(())
    }

    /// Two runs on one engine that failed with module tables, reported later in the order they ran, each carry their
    /// own module's frames, even when both errors read the same; a run's error reads exactly as the thread's did.
    #[test]
    fn each_failed_run_carries_its_own_modules_frames() -> mlua::Result<()> {
        let lua = mlua::Lua::new();
        lua.load(
            "named = function() return setmetatable({}, { __tostring = function() return 'config not found' end }) end",
        )
        .exec()?;
        let runs = ["./a.luau", "./b.luau"].map(|module| {
            failed_thread(
                &lua,
                &format!("fail(coroutine.running(), named(), '[C] function error\\n{module}:1\\n')"),
            )
        });
        let [first, second] = runs;
        let (first, second) = (first?, second?);
        assert_eq!(first.to_string(), second.to_string(), "the two errors should read the same");
        for (error, own, other) in [(&first, "./a.luau", "./b.luau"), (&second, "./b.luau", "./a.luau")] {
            let failure =
                error.downcast_ref::<ModuleFailure>().ok_or_else(|| mlua::Error::runtime("no frames"))?;
            assert_eq!(error.to_string(), failure.error().to_string());
            let source = std::error::Error::source(failure).map(ToString::to_string);
            assert_eq!(source, Some(failure.error().to_string()));
            assert_eq!(failure.frames(), format!("[C] function error\n{own}:1\n"));
            let report = lute_report(error);
            assert!(
                report
                    .starts_with(&format!("config not found\n[C] function error\n{own}:1\n\nstacktrace:\n")),
                "{report}"
            );
            assert!(!report.contains(other), "{report}");
        }
        // context a caller adds to the run's error comes first, then the report the error has on its own
        let with_context = mlua::ErrorContext::context(first.clone(), "job 7");
        assert_eq!(lute_report(&with_context), format!("job 7\n{}", lute_report(&first)));
        Ok(())
    }

    /// A module found by name passes on the frames kept with a table a `require` of it raised and nothing caught; a
    /// table it raised itself, another table, or a string comes back with none.
    #[test]
    fn a_module_found_by_name_passes_on_only_what_require_raised() -> mlua::Result<()> {
        let lua = mlua::Lua::new();
        let globals = lua.globals();
        let typed = lua.create_table()?;
        globals.set("typed", &typed)?;
        let record = lua.create_table()?;
        record.set("value", &typed)?;
        record.set("trace", "[C] function error\n./config.luau:3\n")?;
        globals.set("record", record)?;
        let handler: mlua::Function = lua
            .load("local passed_on = ...\nreturn function(e) kept = passed_on(e, record) return e end")
            .set_name("=__neoc_require")
            .call(lua.create_function(super::passed_on)?)?;
        let xpcall: mlua::Function = globals.get("xpcall")?;
        let rethrow = lua.load("error(typed, 0)").set_name("=__neoc_require").into_function()?;
        globals.set("rethrow", rethrow)?;
        for (body, kept) in [
            ("rethrow()", Some("[C] function error\n./config.luau:3\n")),
            ("error(typed)", None),
            ("error({})", None),
            ("error('boom')", None),
        ] {
            let module = lua.load(body).set_name("@./outer.luau").into_function()?;
            let _: (bool, mlua::Value) = xpcall.call((module, handler.clone()))?;
            assert_eq!(globals.get::<Option<String>>("kept")?.as_deref(), kept, "{body}");
        }
        Ok(())
    }

    /// An error the host raised (a refused module) reaches the requiring code as it was raised, so the command line can
    /// still render it with its call site and fix, and a `pcall` gets the same error.
    #[test]
    fn a_hosts_error_is_left_as_it_was_raised() -> mlua::Result<()> {
        let lua = mlua::Lua::new();
        let refuse = lua.create_function(|_, ()| -> mlua::Result<()> {
            Err(mlua::Error::runtime("permission denied for module \"@lute/system\""))
        })?;
        let xpcall: mlua::Function = lua.globals().get("xpcall")?;
        let (ok, raised): (bool, mlua::Value) = xpcall.call((refuse, require_handler(&lua)?))?;
        assert!(!ok);
        let mlua::Value::Error(error) = raised else { panic!("not the host's error: {raised:?}") };
        assert!(error.to_string().contains("permission denied for module \"@lute/system\""), "{error}");
        Ok(())
    }
}
