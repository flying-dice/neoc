//! Runs `features/*.feature`, the executable specification of the `neoc` command line, with cucumber-rs.
//!
//! Each scenario drives the built `neoc` binary as a user would: it runs it in a scratch folder with a home of its own
//! and a clean environment, and reads what it printed and how it ended. The scenarios never reach into the source.
//! `NEOC=/path/to/neoc cargo test -p neoc --test features` runs them against another binary. The run is strict: a
//! step with no definition, or a skipped one, fails it; so does a run that selects no scenario at all (an unmatched
//! `--name` or `--tags` filter), which cucumber itself reports as a pass; and a program that has not ended after
//! `DEADLINE` is killed and reaped and fails the scenario that started it.

// A step that does not hold, or a fixture that cannot be made, panics: that is how cucumber fails a scenario.
// cucumber hands captured arguments to a step by value.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::needless_pass_by_value
)]

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use clap::{CommandFactory as _, FromArgMatches as _};
use cucumber::gherkin::{Scenario, Step};
use cucumber::tag::Ext as _;
use cucumber::writer::Stats as _;
use cucumber::{World, given, then, when};
use futures::FutureExt as _;
use tempfile::TempDir;

/// How long one program may run before it is killed (the previous black-box runner gave each child 60 seconds).
const DEADLINE: Duration = Duration::from_secs(60);

/// Scenarios that started in this process since the counter was last taken.
static STARTED: AtomicUsize = AtomicUsize::new(0);

/// What a scenario has so far: a scratch world, and what the last run of a program printed.
#[derive(Debug, World)]
#[world(init = Cli::new)]
struct Cli {
    /// Holds `home/` (HOME) and `work/` (where files are written and programs run).
    root: TempDir,
    /// The folder under `work/` that programs run in.
    folder: PathBuf,
    /// The last run, if any.
    run: Option<Run>,
    /// The scenario this world belongs to, to name it when a program overruns its deadline.
    scenario: String,
    /// The environment variables a scenario sets for the programs it runs, after the clean environment is made.
    env: Vec<(String, String)>,
    /// A program started and still running, which the scenario signals and waits for.
    started: Option<Started>,
}

/// A program running in the background, and what it has printed so far.
#[derive(Debug)]
struct Started {
    child: Child,
    stdout: Arc<Mutex<Vec<u8>>>,
    readers: Vec<std::thread::JoinHandle<()>>,
    stderr: Arc<Mutex<Vec<u8>>>,
}

#[derive(Debug)]
struct Run {
    status: i32,
    stdout: String,
    stderr: String,
}

impl Cli {
    fn new() -> Self {
        let root = TempDir::new().unwrap();
        fs::create_dir_all(root.path().join("home")).unwrap();
        fs::create_dir_all(root.path().join("work")).unwrap();
        Self {
            root,
            folder: PathBuf::new(),
            run: None,
            scenario: String::new(),
            env: Vec::new(),
            started: None,
        }
    }

    fn work(&self) -> PathBuf {
        self.root.path().join("work")
    }

    fn write(&self, path: &str, text: &str) {
        let file = self.work().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
    }

    /// Runs `program` (`neoc`, or a path under `work/`) with `args`, in `folder`, with no terminal.
    fn run(&mut self, program: &str, args: &[String]) {
        let mut command = self.command(program, args);
        let out = output_within(&mut command, DEADLINE).unwrap_or_else(|why| {
            panic!(
                "scenario \"{}\": {why}: {} {args:?}",
                self.scenario,
                command.get_program().display()
            )
        });
        self.run = Some(Run {
            status: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        });
    }

    /// Starts `program` as [`Cli::run`] runs it, in the background.
    fn start(&mut self, program: &str, args: &[String]) {
        let mut child = self
            .command(program, args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let (stdout, stderr) = (
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(Mutex::new(Vec::new())),
        );
        let readers = vec![
            collect(child.stdout.take().unwrap(), stdout.clone()),
            collect(child.stderr.take().unwrap(), stderr.clone()),
        ];
        self.started = Some(Started {
            child,
            stdout,
            readers,
            stderr,
        });
    }

    fn started(&mut self) -> &mut Started {
        self.started
            .as_mut()
            .expect("a scenario starts a program before it signals or waits for it")
    }

    /// The command that runs `program` with `args`, in `folder`, in the scenario's clean environment.
    fn command(&self, program: &str, args: &[String]) -> Command {
        let program = if program == "neoc" {
            std::env::var_os("NEOC")
                .map_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_neoc")), PathBuf::from)
        } else {
            self.work().join(program)
        };
        let home = self.root.path().join("home");
        let mut command = Command::new(program);
        command
            .args(args)
            .current_dir(self.work().join(&self.folder));
        // what changes how neoc finds files or modules is set by a scenario on purpose or not at all
        for (name, _) in std::env::vars() {
            if name.starts_with("NEOC_")
                || name.starts_with("LUA_")
                || name == "NO_COLOR"
                || name == "CLICOLOR_FORCE"
            {
                command.env_remove(name);
            }
        }
        command
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_CACHE_HOME");
        command.env("TERM", "dumb").env("RUST_BACKTRACE", "0");
        command.envs(self.env.iter().map(|(name, value)| (name, value)));
        command
    }

    fn last(&self) -> &Run {
        self.run
            .as_ref()
            .expect("a scenario runs a program before it looks at what it printed")
    }
}

/// Reads `pipe` into `into` as it comes, until it closes.
fn collect(
    mut pipe: impl std::io::Read + Send + 'static,
    into: Arc<Mutex<Vec<u8>>>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut buffer = [0u8; 4096];
        while let Ok(n) = pipe.read(&mut buffer) {
            if n == 0 {
                break;
            }
            into.lock().unwrap().extend_from_slice(&buffer[..n]);
        }
    })
}

fn drain(mut pipe: impl std::io::Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        bytes
    })
}

/// Runs `command` with no terminal and collects what it printed, or kills it, waits for it and says so when it has not
/// ended within `deadline`.
fn output_within(command: &mut Command, deadline: Duration) -> Result<Output, String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("could not start: {error}"))?;
    let stdout = drain(child.stdout.take().unwrap());
    let stderr = drain(child.stderr.take().unwrap());
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            break status;
        }
        if started.elapsed() >= deadline {
            // the readers are left to finish on their own: a grandchild may still hold the pipes
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "did not end within its {} s deadline, killed",
                deadline.as_secs_f32()
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Ok(Output {
        status,
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// The words of `line` as a shell would split them, `'single'` and `"double"` quotes keeping spaces together.
fn words(line: &str) -> Vec<String> {
    let (mut out, mut word, mut quote, mut started) = (Vec::new(), String::new(), None, false);
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '\'' | '"') => {
                quote = Some(c);
                started = true;
            }
            (None, c) if c.is_whitespace() => {
                if started || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            (Some(_) | None, c) => word.push(c),
        }
    }
    if started || !word.is_empty() {
        out.push(word);
    }
    out
}

/// neoc wraps its diagnostics to a width and frames them with bars: compare their words, not their line breaks.
fn flat(text: &str) -> String {
    text.replace('│', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn docstring(step: &Step) -> &str {
    // cucumber keeps the line breaks that open and close the doc string
    step.docstring
        .as_deref()
        .expect("this step takes a doc string under it")
        .trim_matches('\n')
}

#[given(regex = r"^a file `([^`]+)` containing:$")]
fn a_file(cli: &mut Cli, path: String, step: &Step) {
    cli.write(&path, &format!("{}\n", docstring(step)));
}

#[given(regex = r"^these files each return their own path: (.+)$")]
fn files_returning_their_path(cli: &mut Cli, paths: String) {
    for path in paths.split(", ") {
        cli.write(path, &format!("return \"{path}\"\n"));
    }
}

#[given(regex = r"^a zip archive `([^`]+)` holding the file `([^`]+)` containing:$")]
fn a_zip(cli: &mut Cli, archive: String, path: String, step: &Step) {
    let file = fs::File::create(cli.work().join(archive)).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    zip.start_file(path, zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(format!("{}\n", docstring(step)).as_bytes())
        .unwrap();
    zip.finish().unwrap();
}

#[given(regex = r"^the environment variable `([^`]+)` is `([^`]*)`$")]
fn environment_variable(cli: &mut Cli, name: String, value: String) {
    cli.env.push((name, value));
}

#[given(regex = r"^I am in the folder `([^`]+)`$")]
fn in_folder(cli: &mut Cli, folder: String) {
    cli.folder = PathBuf::from(folder);
}

#[given(regex = r"^I have run neoc (.+)$")]
fn have_run(cli: &mut Cli, args: String) {
    cli.run("neoc", &words(&args));
    assert_eq!(cli.last().status, 0, "{:?}", cli.last());
}

#[when(regex = r"^I run (\S+)(?: (.*))?$")]
fn run(cli: &mut Cli, program: String, args: String) {
    cli.run(&program, &words(&args));
}

#[when(regex = r"^I start (\S+)(?: (.*))?$")]
fn start(cli: &mut Cli, program: String, args: String) {
    cli.start(&program, &words(&args));
}

#[when(regex = r"^it (prints|says on stderr) `(.+)`$")]
fn it_prints(cli: &mut Cli, stream: String, text: String) {
    let started = Instant::now();
    let printed = if stream == "prints" {
        cli.started().stdout.clone()
    } else {
        cli.started().stderr.clone()
    };
    while !String::from_utf8_lossy(&printed.lock().unwrap()).contains(&text) {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "`{text}` was never printed: {:?}",
            String::from_utf8_lossy(&printed.lock().unwrap())
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[when(regex = r"^I send it (SIGINT|SIGTERM)$")]
fn send_signal(cli: &mut Cli, signal: String) {
    let pid = cli.started().child.id().to_string();
    let sent = Command::new("kill")
        .args([format!("-{}", signal.trim_start_matches("SIG")), pid])
        .status()
        .unwrap();
    assert!(sent.success(), "kill -{signal} failed");
}

#[when(regex = r"^it is still running after (\d+) seconds?$")]
fn still_running(cli: &mut Cli, seconds: u64) {
    std::thread::sleep(Duration::from_secs(seconds));
    let status = cli.started().child.try_wait().unwrap();
    assert!(status.is_none(), "it ended: {status:?}");
}

#[then(regex = r"^it ends within (\d+) seconds?$")]
fn ends_within(cli: &mut Cli, seconds: u64) {
    let Started {
        mut child,
        stdout,
        readers,
        stderr,
    } = cli
        .started
        .take()
        .expect("a scenario starts a program before it waits for it");
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() >= Duration::from_secs(seconds) {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "it did not end within {seconds} s: {:?}",
                String::from_utf8_lossy(&stdout.lock().unwrap())
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    for reader in readers {
        let _ = reader.join();
    }
    let text =
        |bytes: &Arc<Mutex<Vec<u8>>>| String::from_utf8_lossy(&bytes.lock().unwrap()).into_owned();
    cli.run = Some(Run {
        status: status.code().unwrap_or(-1),
        stdout: text(&stdout),
        stderr: text(&stderr),
    });
}

#[then(regex = r"^it exits with status (\d+)$")]
fn exits_with(cli: &mut Cli, status: i32) {
    assert_eq!(cli.last().status, status, "{:?}", cli.last());
}

#[then(regex = r"^stdout is `(.*)`$")]
fn stdout_is(cli: &mut Cli, text: String) {
    assert_eq!(cli.last().stdout.trim(), text, "{:?}", cli.last());
}

#[then(regex = r"^stdout is:$")]
fn stdout_is_lines(cli: &mut Cli, step: &Step) {
    assert_eq!(
        cli.last().stdout.trim().replace("\r\n", "\n"),
        docstring(step),
        "{:?}",
        cli.last()
    );
}

#[then(regex = r"^stdout contains `(.+)`$")]
fn stdout_contains(cli: &mut Cli, text: String) {
    assert!(
        flat(&cli.last().stdout).contains(&flat(&text)),
        "{:?}",
        cli.last()
    );
}

#[then(regex = r"^stdout does not contain `(.+)`$")]
fn stdout_lacks(cli: &mut Cli, text: String) {
    assert!(!cli.last().stdout.contains(&text), "{:?}", cli.last());
}

#[then(regex = r"^stdout contains these in order:$")]
fn stdout_in_order(cli: &mut Cli, step: &Step) {
    let stdout = &cli.last().stdout;
    let mut from = 0;
    for line in docstring(step).lines() {
        let at = stdout[from..]
            .find(line)
            .unwrap_or_else(|| panic!("`{line}` not found in order: {:?}", cli.last()));
        from += at + line.len();
    }
}

#[then(regex = r"^stderr says `(.+)`$")]
fn stderr_says(cli: &mut Cli, text: String) {
    assert!(
        flat(&cli.last().stderr).contains(&flat(&text)),
        "{:?}",
        cli.last()
    );
}

#[then(regex = r"^stderr does not contain `(.+)`$")]
fn stderr_lacks(cli: &mut Cli, text: String) {
    assert!(!cli.last().stderr.contains(&text), "{:?}", cli.last());
}

#[then(regex = r"^the file `([^`]+)` does not exist$")]
fn file_missing(cli: &mut Cli, path: String) {
    assert!(!cli.work().join(&path).exists(), "{path} exists");
}

#[then(regex = r"^the file `([^`]+)` contains `(.*)`$")]
fn file_contains(cli: &mut Cli, path: String, text: String) {
    assert_eq!(fs::read_to_string(cli.work().join(path)).unwrap(), text);
}

/// The options cucumber reads from a command line, for the runner and writer this suite uses.
type Options = cucumber::cli::Opts<
    cucumber::parser::basic::Cli,
    cucumber::runner::basic::Cli,
    cucumber::writer::basic::Cli,
>;

/// The options of `args` alone: cucumber also reads `CUCUMBER_FILTER_TAGS` from the environment for `--tags`, which would
/// filter out the guards' fixed probes (or conflict with their `--name`) in a caller whose shell sets it. Only the real
/// run, which has no `args`, takes its filter from the environment too.
fn without_environment(args: &[&str]) -> Options {
    let command = Options::command().mut_arg("tags", |arg| arg.env(None::<&str>));
    Options::from_arg_matches(&command.get_matches_from(args)).unwrap()
}

/// The options of the process's own command line, less the child-only markers that this binary gives itself (`clap`
/// would refuse them): the real run's filters, including `CUCUMBER_FILTER_TAGS`, come from here.
fn parsed_options() -> Options {
    let args = std::env::args().filter(|arg| arg != CHILD_GUARDS && arg != CHILD_RUN);
    Options::from_arg_matches(&Options::command().get_matches_from(args)).unwrap()
}

/// Runs the features that `filter` selects: how many scenarios started, and whether the run failed.
///
/// cucumber lets a `--name` or `--tags` of the command line replace the filter it is given, so a valid one would run
/// scenarios the platform filter excludes (and inside a guard that expects none). The options are read here (`args`, or
/// the process's own command line when `None`), their filters are taken out and applied on top of `filter` instead.
fn run_features<F>(args: Option<&[&str]>, filter: F) -> (usize, bool)
where
    F: Fn(&cucumber::gherkin::Feature, Option<&cucumber::gherkin::Rule>, &Scenario) -> bool
        + 'static,
{
    STARTED.store(0, Ordering::SeqCst);
    let mut options = args.map_or_else(parsed_options, without_environment);
    let (name, tags) = (options.re_filter.take(), options.tags_filter.take());
    let selected = move |feature: &cucumber::gherkin::Feature,
                         rule: Option<&cucumber::gherkin::Rule>,
                         scenario: &Scenario| {
        filter(feature, rule, scenario)
            && name.as_ref().is_none_or(|re| re.is_match(&scenario.name))
            && tags.as_ref().is_none_or(|expression| {
                expression.eval(
                    feature
                        .tags
                        .iter()
                        .chain(rule.iter().flat_map(|rule| &rule.tags))
                        .chain(scenario.tags.iter()),
                )
            })
    };
    let writer = futures::executor::block_on(
        Cli::cucumber()
            .fail_on_skipped()
            .before(|_, _, scenario, cli| {
                STARTED.fetch_add(1, Ordering::SeqCst);
                cli.scenario.clone_from(&scenario.name);
                async {}.boxed_local()
            })
            .with_cli(options)
            .filter_run(concat!(env!("CARGO_MANIFEST_DIR"), "/features"), selected),
    );
    (
        STARTED.load(Ordering::SeqCst),
        writer.execution_has_failed(),
    )
}

/// A selection that matches no scenario must not count as a pass, and a program that hangs must fail, not stall.
fn check_the_guards() {
    for (what, filter) in [
        (
            "an unmatched tag",
            (|_: &_, _: Option<&_>, s: &Scenario| s.tags.iter().any(|t| t == "no-such-tag"))
                as fn(&_, Option<&_>, &Scenario) -> bool,
        ),
        ("an unmatched name", |_, _, s| s.name == "no such scenario"),
    ] {
        let (ran, failed) = run_features(Some(&["features"]), filter);
        assert!(
            ran == 0 && !failed,
            "{what} should select nothing and not fail by itself"
        );
        assert!(
            !selection_is_valid(ran),
            "a run that selected nothing (via {what}) must be rejected"
        );
    }
    // A valid filter of the command line runs real scenarios (so it is not "nothing selected"), and is applied on top of
    // the platform filter: a scenario the platform excludes stays excluded however it is asked for.
    let wanted = "^A module that failed with a syntax fault is not remembered";
    let (ran, failed) = run_features(Some(&["features", "--name", wanted]), |_, _, _| true);
    assert!(
        ran >= 1 && !failed && selection_is_valid(ran),
        "a valid --name should run its scenarios and pass"
    );
    let (ran, failed) = run_features(Some(&["features", "--tags", "@ac-10"]), |_, _, _| true);
    assert!(
        ran >= 1 && !failed && selection_is_valid(ran),
        "a valid --tags should run its scenarios and pass"
    );
    let (ran, failed) = run_features(Some(&["features", "--name", wanted]), |_, _, _| false);
    assert!(
        ran == 0 && !failed && !selection_is_valid(ran),
        "a --name must not bring back a scenario the platform filter excludes"
    );
    let work = TempDir::new().unwrap();
    fs::write(work.path().join("hang.luau"), "while true do end\n").unwrap();
    let neoc = std::env::var_os("NEOC")
        .map_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_neoc")), PathBuf::from);
    let started = Instant::now();
    let timed_out = output_within(
        Command::new(neoc)
            .args(["run", "hang.luau"])
            .current_dir(work.path()),
        Duration::from_secs(1),
    );
    assert!(
        timed_out.is_err_and(|why| why.contains("deadline")) && started.elapsed() < DEADLINE,
        "a program that does not end must be killed at its deadline"
    );
}

/// At least one scenario ran.
fn selection_is_valid(ran: usize) -> bool {
    ran > 0
}

/// The first argument of the child that `guards_ignore_the_environment` starts: run the guards and nothing else. It is an
/// explicit argument, never read from the environment, so nothing the caller has set can make the normal run skip its
/// suite (an inherited flag once could).
const CHILD_GUARDS: &str = "--child-guards-only";

/// The first argument of the child that `ambient_flags_do_not_suppress_the_run` starts: the real run alone, without
/// the self-checks (which would start children of their own).
const CHILD_RUN: &str = "--child-run-only";

/// The guards give the same verdict when the caller's environment filters scenarios (`CUCUMBER_FILTER_TAGS`): this
/// binary is run again, in that environment, for the guards alone.
fn guards_ignore_the_environment() {
    let status = Command::new(std::env::current_exe().unwrap())
        .arg(CHILD_GUARDS)
        .env("CUCUMBER_FILTER_TAGS", "@no-such-tag")
        .status()
        .unwrap();
    assert!(
        status.success(),
        "the guards fail when CUCUMBER_FILTER_TAGS is set: they must not read it"
    );
}

/// A guard-only flag in the caller's environment (the old `NEOC_FEATURES_GUARDS_ONLY`, or one a caller invents) must not
/// make the target exit without running its suite: the real run is started with such flags set and has to run scenarios.
fn ambient_flags_do_not_suppress_the_run() {
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            CHILD_RUN,
            "--name",
            "^A module that failed with a syntax fault is not remembered",
        ])
        .env("NEOC_FEATURES_GUARDS_ONLY", "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success()
            && stdout
                .lines()
                .any(|line| line.ends_with(" scenarios ran") && !line.starts_with("0 ")),
        "an ambient guard-only flag made the run skip its scenarios: {stdout}"
    );
}

/// Runs the features this process was asked for, on top of the platform filter: how many scenarios ran.
fn run_the_suite() -> usize {
    // `@unix` scenarios use what only Unix has (file names with a colon, `.so` paths, the compiled executable's name)
    let unix = cfg!(unix);
    let (ran, failed) = run_features(None, move |_, _, scenario| {
        unix || !scenario.tags.iter().any(|tag| tag == "unix")
    });
    assert!(!failed, "the features failed");
    assert!(
        selection_is_valid(ran),
        "no scenario ran: nothing matched the features, name or tags given"
    );
    ran
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some(CHILD_GUARDS) => return check_the_guards(),
        Some(CHILD_RUN) => return println!("{} scenarios ran", run_the_suite()),
        _ => {}
    }
    check_the_guards();
    guards_ignore_the_environment();
    ambient_flags_do_not_suppress_the_run();
    println!("{} scenarios ran", run_the_suite());
}
