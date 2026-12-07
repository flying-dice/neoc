//! Zero trust for `neoc run`: a script loads only the modules it was allowed.
//!
//! [`Permissions`] is the [`RequirePolicy`] the CLI installs. A module is allowed by `neoc.json`, by `--allow`, by `-A`
//! or, when a person is at the terminal, by answering the prompt. The same module is never asked about twice in a run.
//!
//! Built-in modules are named with their namespace (`lib:http`); a native module is named bare (`my_lib`), and the
//! prompt says it is native and where its file is. Luau files are not asked about: they run in the same sandbox and
//! can only use what was granted.

use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use neoc_vm::modules::{CallSite, RequirePolicy};

use crate::config::{self, Config};

/// What is asked about: the module, and where in the script it was required.
#[derive(Debug)]
pub struct Request<'a> {
    pub module: &'a str,
    /// The library file, when the module is a native one.
    pub native_file: Option<&'a str>,
    pub site: &'a CallSite,
    /// The text of the line at `site`, when it can be read.
    pub line_text: Option<&'a str>,
    /// The file "allow always" writes.
    pub config: &'a Path,
}

/// A person's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    No,
    Once,
    Always,
}

/// Whoever is asked. Injectable, so the policy is tested without a terminal.
pub trait Prompter: Send {
    fn ask(&mut self, request: &Request<'_>) -> Answer;
}

/// Asks on `output` and reads answers from `input` (stderr and stdin in the CLI), asking again on anything it does not
/// understand. End of input is "no".
pub struct LinePrompter<R, W> {
    input: R,
    output: W,
}

impl<R, W> LinePrompter<R, W> {
    pub fn new(input: R, output: W) -> Self {
        Self { input, output }
    }
}

impl<R: BufRead + Send, W: Write + Send> Prompter for LinePrompter<R, W> {
    fn ask(&mut self, request: &Request<'_>) -> Answer {
        let Request {
            module,
            native_file,
            site,
            line_text,
            config,
        } = request;
        let what = match native_file {
            Some(file) => format!("native module {module} ({file})"),
            None => (*module).to_owned(),
        };
        let _ = writeln!(self.output, "\u{26a0} neoc wants to load {what}");
        match line_text {
            Some(text) => {
                let _ = writeln!(self.output, "  at {site}   {text}");
            }
            None => {
                let _ = writeln!(self.output, "  at {site}");
            }
        }
        self.read_answer(config)
    }
}

impl<R: BufRead + Send, W: Write + Send> LinePrompter<R, W> {
    /// Asks, once and for all of them, about the modules a package's `neoc.json` lists in its `allow`: the package
    /// asks, the person decides. "Always" is kept in `trust`.
    pub fn ask_package(&mut self, package: &str, modules: &[String], trust: &Path) -> Answer {
        let _ = writeln!(
            self.output,
            "\u{26a0} {package} asks to load these modules:"
        );
        for module in modules {
            let _ = writeln!(self.output, "    {module}");
        }
        self.read_answer(trust)
    }

    /// Reads the answer to "Allow?" (`writes` is the file "always" is kept in), asking again on anything it does not
    /// understand.
    fn read_answer(&mut self, writes: &Path) -> Answer {
        loop {
            let _ = write!(
                self.output,
                "Allow? [n]o / allow [o]nce / allow [a]lways (writes {}) \u{203a} ",
                writes.display()
            );
            let _ = self.output.flush();
            let mut line = String::new();
            if !matches!(self.input.read_line(&mut line), Ok(n) if n > 0) {
                let _ = writeln!(self.output);
                return Answer::No;
            }
            match line.trim().to_ascii_lowercase().as_str() {
                "" | "n" | "no" => return Answer::No,
                "o" | "once" => return Answer::Once,
                "a" | "always" => return Answer::Always,
                _ => {}
            }
        }
    }
}

/// How a refusal tells the person to fix it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Context {
    /// `neoc run`: allow it in `neoc.json`, with `--allow`, or with `-A`.
    Run,
    /// A compiled executable, which was built with a fixed list and asks no one.
    Compiled,
}

#[derive(Default)]
struct State {
    /// Allowed for good: `neoc.json`, `--allow` and "allow always".
    granted: BTreeSet<String>,
    /// Allowed for this run by an "allow once" answer: never carried into a compiled executable.
    once: BTreeSet<String>,
    denied: BTreeSet<String>,
    /// The file "allow always" writes: the one named, or the one it created.
    config: Option<PathBuf>,
}

/// The CLI's require policy.
pub struct Permissions {
    allow_all: bool,
    context: Context,
    /// The directory a new `neoc.json` goes in.
    dir: PathBuf,
    /// A second file "allow always" records the module in, as accepted: the trust store, for a package that is a folder
    /// (the answer goes to its own `neoc.json`, which is the package's request, and the request must not ask again).
    accepted: Option<PathBuf>,
    /// The source of `<eval>`, which is not a file.
    eval_source: Option<String>,
    /// The script being run: the name its chunk has (as Lute names it, `./main.luau`) and the file it was read from,
    /// which is where a line at a call site in it is read, as the name may not be that file's path.
    script: Option<(String, PathBuf)>,
    prompter: Option<Mutex<Box<dyn Prompter>>>,
    state: Mutex<State>,
}

impl Permissions {
    /// A policy that grants `allow` (from `neoc.json` and `--allow`) and, with `allow_all`, everything.
    #[must_use]
    pub fn new(
        allow: impl IntoIterator<Item = String>,
        allow_all: bool,
        context: Context,
        dir: PathBuf,
    ) -> Self {
        let state = State {
            granted: allow.into_iter().collect(),
            ..State::default()
        };
        Self {
            allow_all,
            context,
            dir,
            accepted: None,
            eval_source: None,
            script: None,
            prompter: None,
            state: Mutex::new(state),
        }
    }

    /// Records the file "allow always" writes (made if it is not there), so it updates that one rather than starting
    /// another: the `neoc.json` that was found, a package's own, or an archive's file in the trust store.
    #[must_use]
    pub fn with_config(self, path: Option<PathBuf>) -> Self {
        self.lock().config = path;
        self
    }

    /// Records what "allow always" writes in `path` as well (see the field).
    #[must_use]
    pub fn with_acceptance(mut self, path: Option<PathBuf>) -> Self {
        self.accepted = path;
        self
    }

    /// Asks `prompter` about a module that is not granted.
    #[must_use]
    pub fn with_prompter(mut self, prompter: Box<dyn Prompter>) -> Self {
        self.prompter = Some(Mutex::new(prompter));
        self
    }

    /// The source of the `<eval>` chunk, shown at the call site.
    #[must_use]
    pub fn with_eval_source(mut self, source: &str) -> Self {
        self.eval_source = Some(source.to_owned());
        self
    }

    /// The script file being run, by the path it was opened by: a call site in it shows its line from that file, not
    /// from the file its chunk's name would name (`a\b.lua` is named `./a/b.lua`, a different file where `\` is no
    /// separator).
    #[must_use]
    pub fn with_script(mut self, path: &str) -> Self {
        self.script = Some((neoc_vm::resolve::lute_path(path), PathBuf::from(path)));
        self
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn line_text(&self, site: &CallSite) -> Option<String> {
        let text = if site.chunk == "<eval>" {
            self.eval_source.clone()?
        } else {
            let file = self
                .script
                .as_ref()
                .filter(|(name, _)| *name == site.chunk)
                .map_or_else(|| Path::new(&site.chunk), |(_, path)| path.as_path());
            fs::read_to_string(file).ok()?
        };
        let line = text.lines().nth(site.line.checked_sub(1)?)?.trim();
        (!line.is_empty()).then(|| line.to_owned())
    }

    fn refusal(&self, module: &str) -> String {
        match self.context {
            Context::Run => format!(
                "not allowed. Add \"{module}\" to \"allow\" in {}, run with --allow {module}, or run with -A",
                config::FILE_NAME
            ),
            Context::Compiled => format!(
                "this executable was built without it. Rebuild it with \"{module}\" allowed ({}, --allow {module} or -A)",
                config::FILE_NAME
            ),
        }
    }

    /// The file "allow always" writes.
    fn config_path(&self, state: &State) -> PathBuf {
        state
            .config
            .clone()
            .unwrap_or_else(|| self.dir.join(config::FILE_NAME))
    }

    /// Adds `module` to the config file ("allow always"), creating it when it is not there yet: `neoc.json` in the
    /// working directory unless [`Permissions::with_config`] named another file.
    fn remember(&self, state: &mut State, module: &str) {
        let path = self.config_path(state);
        let saved = if path.is_file() {
            Config::load(&path).and_then(|mut config| config.add_and_save(module))
        } else {
            config::create_with(&path, module)
        };
        match saved {
            Ok(()) => state.config = Some(path.clone()),
            Err(e) => eprintln!("warning: {e}; {module} is allowed for this run only"),
        }
        if let Some(accepted) = self.accepted.as_ref().filter(|accepted| **accepted != path)
            && let Err(e) = config::record(accepted, &[module.to_owned()])
        {
            eprintln!("warning: {e}; the next run asks about {module} again");
        }
    }
}

impl Permissions {
    /// The decision for `module`, a native one when `native_file` is its file.
    fn decide(
        &self,
        module: &str,
        native_file: Option<&str>,
        site: &CallSite,
    ) -> Result<(), String> {
        if self.allow_all {
            return Ok(());
        }
        // held while asking: one prompt at a time, and a second require of the module waits for the answer
        let mut state = self.lock();
        if state.granted.contains(module) || state.once.contains(module) {
            return Ok(());
        }
        if state.denied.contains(module) {
            return Err(self.refusal(module));
        }
        let Some(prompter) = &self.prompter else {
            return Err(self.refusal(module));
        };
        let config = self.config_path(&state);
        // `neoc.json` when it sits in the working directory, as that is what the person knows it by
        let config = config
            .strip_prefix(&self.dir)
            .map_or(config.clone(), Path::to_path_buf);
        let line_text = self.line_text(site);
        let answer = prompter
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .ask(&Request {
                module,
                native_file,
                site,
                line_text: line_text.as_deref(),
                config: &config,
            });
        match answer {
            Answer::No => {
                state.denied.insert(module.to_owned());
                return Err(self.refusal(module));
            }
            Answer::Once => {
                state.once.insert(module.to_owned());
            }
            Answer::Always => {
                self.remember(&mut state, module);
                state.granted.insert(module.to_owned());
            }
        }
        Ok(())
    }
}

impl RequirePolicy for Permissions {
    fn permit(&self, module: &str, site: &CallSite) -> Result<(), String> {
        self.decide(module, None, site)
    }

    fn permit_native(&self, module: &str, file: &str, site: &CallSite) -> Result<(), String> {
        self.decide(module, Some(file), site)
    }

    /// A bare name the person allowed that no library answers to is a native module that is probably not built yet.
    fn not_found(&self, module: &str) -> Option<String> {
        (self.context == Context::Run && !module.contains(':') && self.lock().granted.contains(module)).then(|| {
            format!(
                "{module} is allowed, but no library of that name was found above. If it is a Rust module, build it first \
                 with `cargo build --release` in its crate"
            )
        })
    }

    /// What a compiled executable may carry: `neoc.json`, `--allow` and "allow always", never "allow once".
    fn granted(&self) -> Option<Vec<String>> {
        (!self.allow_all).then(|| self.lock().granted.iter().cloned().collect())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::Arc;

    use super::*;

    fn site(line: usize) -> CallSite {
        CallSite {
            chunk: "a.lua".into(),
            line,
        }
    }

    /// A prompter that answers from a script and counts its questions.
    struct Scripted(Arc<Mutex<Vec<Answer>>>, Arc<Mutex<u32>>);

    impl Prompter for Scripted {
        fn ask(&mut self, _: &Request<'_>) -> Answer {
            *self.1.lock().unwrap() += 1;
            self.0.lock().unwrap().remove(0)
        }
    }

    fn asked(dir: &Path, answers: Vec<Answer>) -> (Permissions, Arc<Mutex<u32>>) {
        let count = Arc::new(Mutex::new(0));
        let policy = Permissions::new([], false, Context::Run, dir.to_path_buf()).with_prompter(
            Box::new(Scripted(Arc::new(Mutex::new(answers)), count.clone())),
        );
        (policy, count)
    }

    #[test]
    fn granted_modules_load_and_others_are_refused_with_the_fixes() {
        let policy = Permissions::new(["lib:json".to_owned()], false, Context::Run, PathBuf::new());
        assert!(policy.permit("lib:json", &site(1)).is_ok());
        let reason = policy.permit("lib:http", &site(2)).unwrap_err();
        assert!(
            reason.contains("neoc.json")
                && reason.contains("--allow lib:http")
                && reason.contains("-A"),
            "{reason}"
        );
        assert_eq!(policy.granted().unwrap(), ["lib:json"]);
    }

    #[test]
    fn allow_all_grants_everything_and_carries_no_list() {
        let policy = Permissions::new([], true, Context::Run, PathBuf::new());
        assert!(policy.permit("std:fs", &site(1)).is_ok());
        assert_eq!(policy.granted(), None);
    }

    #[test]
    fn a_compiled_executable_says_it_was_built_without_the_module() {
        let policy = Permissions::new([], false, Context::Compiled, PathBuf::new());
        assert!(
            policy
                .permit("std:fs", &site(1))
                .unwrap_err()
                .contains("built without it")
        );
    }

    #[test]
    fn once_allows_for_the_run_and_asks_once() {
        let dir = tempfile::tempdir().unwrap();
        let (policy, count) = asked(dir.path(), vec![Answer::Once]);
        assert!(policy.permit("lib:http", &site(1)).is_ok());
        assert!(policy.permit("lib:http", &site(9)).is_ok());
        assert_eq!(*count.lock().unwrap(), 1);
        assert!(!dir.path().join(config::FILE_NAME).exists());
    }

    #[test]
    fn a_native_module_is_asked_about_by_its_bare_name_and_file() {
        let mut out = Vec::new();
        let answer = LinePrompter::new(Cursor::new("o\n".to_owned()), &mut out).ask(&Request {
            module: "my_lib",
            native_file: Some("./my_lib.dylib"),
            site: &site(3),
            line_text: None,
            config: Path::new("neoc.json"),
        });
        assert_eq!(answer, Answer::Once);
        let shown = String::from_utf8(out).unwrap();
        assert!(
            shown
                .starts_with("\u{26a0} neoc wants to load native module my_lib (./my_lib.dylib)\n"),
            "{shown}"
        );
        let dir = tempfile::tempdir().unwrap();
        let (policy, _) = asked(dir.path(), vec![Answer::Always]);
        assert!(
            policy
                .permit_native("my_lib", "./my_lib.so", &site(1))
                .is_ok()
        );
        assert_eq!(
            Config::load(&dir.path().join(config::FILE_NAME))
                .unwrap()
                .allow,
            ["my_lib"]
        );
    }

    #[test]
    fn a_compiled_executable_carries_what_is_allowed_for_good_and_never_a_once() {
        let dir = tempfile::tempdir().unwrap();
        let (policy, _) = asked(dir.path(), vec![Answer::Once, Answer::Always]);
        let policy = Permissions {
            state: Mutex::new(State {
                granted: ["std:fs".to_owned()].into(),
                ..State::default()
            }),
            ..policy
        };
        assert!(policy.permit("lib:http", &site(1)).is_ok());
        assert!(policy.permit("lib:json", &site(2)).is_ok());
        // the once answer loads for the run but is not carried
        assert!(policy.permit("lib:http", &site(3)).is_ok());
        assert_eq!(policy.granted().unwrap(), ["lib:json", "std:fs"]);
    }

    #[test]
    fn an_allowed_bare_name_nobody_answers_to_says_to_build_the_library() {
        let policy = Permissions::new(
            ["my_lib".to_owned(), "lib:json".to_owned()],
            false,
            Context::Run,
            PathBuf::new(),
        );
        assert!(
            policy
                .not_found("my_lib")
                .unwrap()
                .contains("cargo build --release")
        );
        assert!(policy.not_found("other").is_none() && policy.not_found("lib:json").is_none());
        let compiled = Permissions::new(
            ["my_lib".to_owned()],
            false,
            Context::Compiled,
            PathBuf::new(),
        );
        assert!(compiled.not_found("my_lib").is_none());
    }

    #[test]
    fn no_refuses_and_is_remembered_for_the_run() {
        let dir = tempfile::tempdir().unwrap();
        let (policy, count) = asked(dir.path(), vec![Answer::No]);
        assert!(policy.permit("lib:http", &site(1)).is_err());
        assert!(policy.permit("lib:http", &site(2)).is_err());
        assert_eq!(*count.lock().unwrap(), 1);
    }

    #[test]
    fn always_creates_the_config_and_then_updates_it() {
        let dir = tempfile::tempdir().unwrap();
        let (policy, _) = asked(dir.path(), vec![Answer::Always, Answer::Always]);
        assert!(policy.permit("std:fs", &site(1)).is_ok());
        assert!(policy.permit("lib:http", &site(2)).is_ok());
        let written = Config::load(&dir.path().join(config::FILE_NAME)).unwrap();
        assert_eq!(written.allow, ["lib:http", "std:fs"]);
    }

    #[test]
    fn always_also_records_the_module_as_accepted_where_one_is_given() {
        let dir = tempfile::tempdir().unwrap();
        let trust = dir.path().join("trust/abc.json");
        let (policy, _) = asked(dir.path(), vec![Answer::Always]);
        let policy = policy.with_acceptance(Some(trust.clone()));
        assert!(policy.permit("std:fs", &site(1)).is_ok());
        assert_eq!(
            Config::load(&dir.path().join(config::FILE_NAME))
                .unwrap()
                .allow,
            ["std:fs"]
        );
        assert_eq!(Config::load(&trust).unwrap().allow, ["std:fs"]);
    }

    #[test]
    fn always_updates_the_config_that_was_found() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(config::FILE_NAME);
        fs::write(&path, r#"{"name":"x","allow":["std:fs"]}"#).unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let (policy, _) = asked(elsewhere.path(), vec![Answer::Always]);
        let policy = policy.with_config(Some(path.clone()));
        assert!(policy.permit("lib:json", &site(1)).is_ok());
        assert_eq!(Config::load(&path).unwrap().allow, ["lib:json", "std:fs"]);
        assert!(!elsewhere.path().join(config::FILE_NAME).exists());
    }

    /// A script on a real policed engine: the answer to the prompt decides the `require`, `always` writes `neoc.json`,
    /// and the call site the prompt shows is the line of the `require`.
    #[test]
    fn a_policed_engine_asks_at_the_require_and_always_writes_the_config() {
        struct Sink(Arc<Mutex<Vec<u8>>>);
        impl Write for Sink {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("a.lua");
        fs::write(
            &script,
            "local x = 1\nlocal json = require(\"lib:json\")\nreturn json ~= nil\n",
        )
        .unwrap();
        let shown = Arc::new(Mutex::new(Vec::new()));
        // the site names the script as it was loaded, so run from its path
        let chunk = script.to_string_lossy().into_owned();
        let policy = Arc::new(
            Permissions::new([], false, Context::Run, dir.path().to_path_buf()).with_prompter(
                Box::new(LinePrompter::new(Cursor::new("a\n"), Sink(shown.clone()))),
            ),
        );
        let lua = neoc_vm::package::make_engine(
            neoc_vm::Life::new(),
            &neoc_vm::PackageConfig::default().policed(policy.clone()),
        )
        .unwrap();
        let ran: bool = neoc_vm::load_source(&lua, fs::read_to_string(&script).unwrap())
            .set_name(chunk.as_str())
            .eval()
            .unwrap();
        assert!(ran);
        let shown = String::from_utf8(shown.lock().unwrap().clone()).unwrap();
        assert!(
            shown.contains(&format!(
                "at {chunk}:2   local json = require(\"lib:json\")"
            )),
            "{shown}"
        );
        assert!(shown.contains("(writes neoc.json)"), "{shown}");
        assert_eq!(
            Config::load(&dir.path().join(config::FILE_NAME))
                .unwrap()
                .allow,
            ["lib:json"]
        );
        assert_eq!(policy.granted().unwrap(), ["lib:json"]);
    }

    /// A prompter that keeps the line each question shows, and allows once.
    struct Shown(Arc<Mutex<Vec<Option<String>>>>);

    impl Prompter for Shown {
        fn ask(&mut self, request: &Request<'_>) -> Answer {
            self.0
                .lock()
                .unwrap()
                .push(request.line_text.map(str::to_owned));
            Answer::Once
        }
    }

    /// Story 002: the prompt shows the source line of the `require`, read from the script file that is running, not from
    /// the file its chunk's name names. A script at `a\b.lua` is named `./a/b.lua` (as Lute names it), another file
    /// where `\` is no separator; where it is one, the two are the same file.
    #[test]
    fn the_line_shown_is_read_from_the_script_that_is_running() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("a")).unwrap();
        fs::write(
            dir.path().join("a/b.lua"),
            "-- another file\nlocal other = true\n",
        )
        .unwrap();
        let script = format!("{}/a\\b.lua", dir.path().display());
        fs::write(&script, "local x = 1\nlocal http = require(\"lib:http\")\n").unwrap();
        let shown = Arc::new(Mutex::new(Vec::new()));
        let policy = Permissions::new([], false, Context::Run, dir.path().to_path_buf())
            .with_prompter(Box::new(Shown(shown.clone())))
            .with_script(&script);
        let site = CallSite {
            chunk: neoc_vm::resolve::lute_path(&script),
            line: 2,
        };
        assert!(policy.permit("lib:http", &site).is_ok());
        assert_eq!(
            *shown.lock().unwrap(),
            [Some("local http = require(\"lib:http\")".to_owned())]
        );
    }

    fn line_prompt(input: &str) -> (Answer, String) {
        let mut out = Vec::new();
        let answer = LinePrompter::new(Cursor::new(input.to_owned()), &mut out).ask(&Request {
            module: "lib:http",
            native_file: None,
            site: &site(12),
            line_text: Some("local http = require(\"lib:http\")"),
            config: Path::new("neoc.json"),
        });
        (answer, String::from_utf8(out).unwrap())
    }

    #[test]
    fn the_prompt_names_the_module_the_call_site_and_the_choices() {
        let (answer, shown) = line_prompt("a\n");
        assert_eq!(answer, Answer::Always);
        assert_eq!(
            shown,
            "\u{26a0} neoc wants to load lib:http\n  at a.lua:12   local http = require(\"lib:http\")\n\
             Allow? [n]o / allow [o]nce / allow [a]lways (writes neoc.json) \u{203a} "
        );
    }

    #[test]
    fn a_package_asks_once_listing_every_module_it_requests() {
        let mut out = Vec::new();
        let modules = ["lib:json".to_owned(), "std:fs".to_owned()];
        let answer = LinePrompter::new(Cursor::new("a\n".to_owned()), &mut out).ask_package(
            "app.zip",
            &modules,
            Path::new("trust/x.json"),
        );
        assert_eq!(answer, Answer::Always);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "\u{26a0} app.zip asks to load these modules:\n    lib:json\n    std:fs\n\
             Allow? [n]o / allow [o]nce / allow [a]lways (writes trust/x.json) \u{203a} "
        );
    }

    #[test]
    fn answers_map_enter_and_eof_to_no_and_invalid_input_asks_again() {
        assert_eq!(line_prompt("\n").0, Answer::No);
        assert_eq!(line_prompt("n\n").0, Answer::No);
        assert_eq!(line_prompt("").0, Answer::No);
        assert_eq!(line_prompt("O\n").0, Answer::Once);
        let (answer, shown) = line_prompt("maybe\nonce\n");
        assert_eq!(answer, Answer::Once);
        assert_eq!(shown.matches("Allow?").count(), 2);
    }
}
