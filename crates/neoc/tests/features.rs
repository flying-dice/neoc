//! Runs `features/*.feature`, the executable specification of the `neoc` command line, with cucumber-rs, and the
//! `features/` folder of each runtime crate (`crates/neoc-vm*`: a module's capabilities, as stories);
//! `-- --input "$PWD/<crate>/features/*.feature"` runs one crate's alone, and `--input <path>` one file or folder.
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

#[path = "support/package_install.rs"]
mod package_install;

/// How long one program may run before it is killed (the previous black-box runner gave each child 60 seconds).
const DEADLINE: Duration = Duration::from_secs(60);

/// How long a program of a `@slow` scenario may run: one that does deliberately costly work (a password hash that
/// takes a gibibyte of memory, as Lute's does).
const SLOW_DEADLINE: Duration = Duration::from_secs(600);

/// Scenarios that started in this process since the counter was last taken.
static STARTED: AtomicUsize = AtomicUsize::new(0);

/// The `neoc` under test: `NEOC` if set, else the binary cargo built for this test.
fn neoc_binary() -> PathBuf {
    std::env::var_os("NEOC")
        .map_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_neoc")), PathBuf::from)
}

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
    /// Where the programs run instead of the scratch folder, for the scenarios that run in another checkout.
    cwd: Option<PathBuf>,
    /// What the same script printed under Lute (in its Docker image), for the scenarios that compare the two.
    lute: Option<Run>,
    /// What the programs read on standard input, for the scenarios that pipe something in; none reads nothing.
    stdin: Option<String>,
    /// How long each program may run: `DEADLINE`, or `SLOW_DEADLINE` in a `@slow` scenario.
    deadline: Duration,
    /// A program started and still running, which the scenario signals and waits for.
    started: Option<Started>,
    /// How the containers of Lute's image a scenario runs neoc and Lute in are set up.
    container: Container,
    /// The package release host lives until the scenario takes it offline or the world is dropped.
    releases: Option<package_install::Releases>,
}

/// How a scenario's containers run (`in Lute's image`): further `docker create` options, the system calls their
/// system refuses, and the variables their programs start without.
#[derive(Debug, Default)]
struct Container {
    options: Vec<String>,
    refused: Vec<String>,
    unset: Vec<String>,
    /// The address space, in KiB, a program may map (`ulimit -v`); none sets no limit.
    address_space: Option<u64>,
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
            cwd: None,
            lute: None,
            stdin: None,
            deadline: DEADLINE,
            started: None,
            container: Container::default(),
            releases: None,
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
        let program = self.program(program);
        self.run_path(program, args);
    }

    /// Starts `program` as [`Cli::run`] runs it, in the background.
    fn start(&mut self, program: &str, args: &[String]) {
        self.start_to(program, args, Stdio::piped());
    }

    /// [`Cli::start`] with the program's standard output `stdout`: a piped one is collected as it comes, any other
    /// leaves [`Started::stdout`] empty.
    fn start_to(&mut self, program: &str, args: &[String], stdout: Stdio) {
        let mut child = self
            .command(program, args)
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let (stdout, stderr) = (
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(Mutex::new(Vec::new())),
        );
        let mut readers = vec![collect(child.stderr.take().unwrap(), stderr.clone())];
        if let Some(pipe) = child.stdout.take() {
            readers.push(collect(pipe, stdout.clone()));
        }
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

    /// The path of `program`: `neoc` is the binary under test, anything else a path under `work/`.
    fn program(&self, program: &str) -> PathBuf {
        if program == "neoc" {
            neoc_binary()
        } else {
            self.work().join(program)
        }
    }

    /// The command that runs `program` (as [`Cli::program`] finds it) with `args`.
    fn command(&self, program: &str, args: &[String]) -> Command {
        self.command_at(self.program(program), args)
    }

    /// Runs the program at `program` as [`Cli::command_at`] sets it up, with the scenario's input and deadline.
    fn run_path(&mut self, program: PathBuf, args: &[String]) {
        let mut command = self.command_at(program, args);
        let out = output_within(&mut command, self.stdin.as_deref(), self.deadline).unwrap_or_else(
            |why| {
                panic!(
                    "scenario \"{}\": {why}: {} {args:?}",
                    self.scenario,
                    command.get_program().display()
                )
            },
        );
        self.run = Some(Run {
            status: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        });
    }

    /// The command that runs the program at `program` with `args`, in `cwd` if the scenario set one and in `folder`
    /// otherwise, with a clean environment.
    fn command_at(&self, program: PathBuf, args: &[String]) -> Command {
        let home = self.root.path().join("home");
        let mut command = Command::new(program);
        command.args(args).current_dir(
            self.cwd
                .clone()
                .unwrap_or_else(|| self.work().join(&self.folder)),
        );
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

/// Runs `command` with no terminal, `stdin` piped in (or nothing to read), and collects what it printed, or kills it,
/// waits for it and says so when it has not ended within `deadline`.
fn output_within(
    command: &mut Command,
    stdin: Option<&str>,
    deadline: Duration,
) -> Result<Output, String> {
    output_within_to(command, stdin, deadline, Stdio::piped())
}

/// [`output_within`] with the program's standard output `stdout`: a piped one is collected, any other leaves
/// `Output::stdout` empty.
fn output_within_to(
    command: &mut Command,
    stdin: Option<&str>,
    deadline: Duration,
    stdout: Stdio,
) -> Result<Output, String> {
    let mut child = command
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(stdout)
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("could not start: {error}"))?;
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        // written from a thread of its own and then closed, so the program sees the end of its input
        let text = text.to_owned();
        std::thread::spawn(move || pipe.write_all(text.as_bytes()));
    }
    let stdout = child.stdout.take().map(drain);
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
        stdout: stdout.map_or_else(Vec::new, |reader| reader.join().unwrap_or_default()),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// A pipe whose read end is already closed, as the standard output of a program: a write to it fails, with no
/// race against a reader that is still going away.
fn pipe_nobody_reads() -> Stdio {
    let (reader, writer) = std::io::pipe().expect("a pipe");
    drop(reader);
    Stdio::from(writer)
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

/// Share and publish to a local fixture, then run the installed release.
#[when(
    regex = r"^a (Luau|native) author shares, publishes twice and installs from a local GitHub fixture$"
)]
fn publish_install(cli: &mut Cli, kind: String) {
    run_author_fixture(cli, &kind);
}

#[when("an author tries to publish incomplete commits and receives GitHub API errors")]
fn publish_refusals(cli: &mut Cli) {
    run_author_fixture(cli, "refusals");
}

fn run_author_fixture(cli: &mut Cli, kind: &str) {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let mut command = Command::new(python);
    command
        .arg("-I")
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/author_fixture.py"))
        .arg(kind)
        .arg(neoc_binary())
        .current_dir(cli.work());
    let output = output_within(&mut command, None, cli.deadline).expect("author fixture timed out");
    cli.run = Some(Run {
        status: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    });
}

/// The native fixture module (`crates/neoc-module/tests/fixture`), built once per variant (`features` picks one the
/// loader must refuse), and its library. Built from its own folder, as a user builds a module, and without the test
/// run's RUSTFLAGS, which would replace the macOS link setting its `.cargo/config.toml` carries.
fn native_fixture(features: &str) -> PathBuf {
    static BUILD: Mutex<()> = Mutex::new(());
    let _one_at_a_time = BUILD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = workspace
        .join("target/native-fixture")
        .join(if features.is_empty() { "ok" } else { features });
    let mut build = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    build.args(["build", "--target-dir"]).arg(&target);
    build
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS");
    if !features.is_empty() {
        build.args(["--features", features]);
    }
    let status = build
        .current_dir(workspace.join("crates/neoc-module/tests/fixture"))
        .status()
        .unwrap();
    assert!(status.success(), "building the native fixture");
    let extension = if cfg!(target_os = "macos") {
        "dylib"
    } else {
        "so"
    };
    target
        .join("debug")
        .join(format!("libhello_native.{extension}"))
}

/// Puts the fixture variant at `path` under the scenario's `work/`; `LIB` in the path is this platform's library
/// extension.
fn place_native_fixture(cli: &Cli, features: &str, path: &str) {
    let extension = if cfg!(target_os = "macos") {
        "dylib"
    } else {
        "so"
    };
    let target = cli.work().join(path.replace("LIB", extension));
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::copy(native_fixture(features), target).unwrap();
}

#[given(regex = r"^the native fixture module is at `([^`]+)`$")]
fn native_fixture_at(cli: &mut Cli, path: String) {
    place_native_fixture(cli, "", &path);
}

#[given(regex = r"^the native fixture module built for another neoc is at `([^`]+)`$")]
fn stale_native_fixture_at(cli: &mut Cli, path: String) {
    place_native_fixture(cli, "stale-abi", &path);
}

#[given(regex = r"^the native fixture module's build b is at `([^`]+)`$")]
fn build_b_native_fixture_at(cli: &mut Cli, path: String) {
    place_native_fixture(cli, "build-b", &path);
}

#[given(regex = r"^the native fixture module with no ABI is at `([^`]+)`$")]
fn bare_native_fixture_at(cli: &mut Cli, path: String) {
    place_native_fixture(cli, "no-abi", &path);
}

/// A file of `size` MiB of zeros, made without writing them (it is sparse where the system allows).
#[given(regex = r"^a file `([^`]+)` of (\d+) MiB$")]
fn a_file_of_size(cli: &mut Cli, path: String, size: u64) {
    let file = cli.work().join(path.replace(
        "LIB",
        if cfg!(target_os = "macos") {
            "dylib"
        } else {
            "so"
        },
    ));
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::File::create(file)
        .unwrap()
        .set_len(size * 1024 * 1024)
        .unwrap();
}

#[given(regex = r"^the file `([^`]+)` cannot be read$")]
fn unreadable_file(cli: &mut Cli, path: String) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let file = cli.work().join(path);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        assert!(
            fs::File::open(&file).is_err(),
            "this scenario needs a file its user cannot read, and {} can still read {} after its permissions were \
             removed (root, or a file system that ignores file modes, does): run it as a user without that privilege",
            std::env::var("USER").unwrap_or_else(|_| "the user running the tests".to_owned()),
            file.display()
        );
    }
    #[cfg(not(unix))]
    let _ = (cli, path);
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

#[given(regex = r"^a copy of neoc at `([^`]+)`$")]
fn a_copy_of_neoc(cli: &mut Cli, path: String) {
    let copy = cli.work().join(path);
    fs::create_dir_all(copy.parent().unwrap()).unwrap();
    // the copy keeps the original's permissions, so it can be run
    fs::copy(neoc_binary(), &copy).unwrap();
    // Linux refuses to start a program while its file is open for writing anywhere (`ETXTBSY`), and a program another
    // scenario started while the copy was written holds that write open until its own `exec`. Run the copy until it
    // starts: once it has, nothing holds the file open for writing again, so the scenario's run of it cannot be refused.
    let started = Instant::now();
    loop {
        let ran = Command::new(&copy)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        match ran {
            Err(error)
                if error.kind() == std::io::ErrorKind::ExecutableFileBusy
                    && started.elapsed() < Duration::from_secs(10) =>
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            ran => {
                assert!(ran.unwrap().success(), "the copy of neoc does not run");
                break;
            }
        }
    }
}

#[given(regex = r"^the environment variable `([^`]+)` is `([^`]*)`$")]
fn environment_variable(cli: &mut Cli, name: String, value: String) {
    cli.env.push((name, value));
}

#[given(regex = r"^standard input holds:$")]
fn standard_input(cli: &mut Cli, step: &Step) {
    cli.stdin = Some(format!("{}\n", docstring(step)));
}

#[given(regex = r"^I am in the folder `([^`]+)`$")]
fn in_folder(cli: &mut Cli, folder: String) {
    let path = cli.work().join(&folder);
    fs::create_dir_all(path).unwrap();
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

/// Runs neoc with its standard output a pipe whose read end is closed before it starts, so the first write to it fails.
#[when(regex = r"^neoc runs `([^`]*)` with its standard output a pipe nobody reads$")]
fn run_with_an_unread_pipe(cli: &mut Cli, args: String) {
    let mut command = cli.command("neoc", &words(&args));
    let out = output_within_to(&mut command, None, cli.deadline, pipe_nobody_reads())
        .unwrap_or_else(|why| panic!("scenario \"{}\": {why}: neoc {args}", cli.scenario));
    cli.run = Some(Run {
        status: out.status.code().unwrap_or(-1),
        stdout: String::new(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    });
}

#[when(regex = r"^I start (\S+)(?: (.*))?$")]
fn start(cli: &mut Cli, program: String, args: String) {
    cli.start(&program, &words(&args));
}

#[when(regex = r"^neoc starts `([^`]*)` with its standard output the file `([^`]+)`$")]
fn start_to_a_file(cli: &mut Cli, args: String, path: String) {
    let file = fs::File::create(cli.work().join(path)).unwrap();
    cli.start_to("neoc", &words(&args), Stdio::from(file));
}

/// What a script that waits for a file waits for: the scenario decides when it goes on, not a clock.
#[when(regex = r"^I create the file `([^`]+)`$")]
fn create_file(cli: &mut Cli, path: String) {
    cli.write(&path, "");
}

#[when(regex = r"^the file `([^`]+)` comes to contain `(.+)`$")]
fn file_comes_to_contain(cli: &mut Cli, path: String, text: String) {
    let file = cli.work().join(&path);
    let started = Instant::now();
    while !fs::read_to_string(&file).unwrap().contains(&text) {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "`{text}` never reached {path}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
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

#[when(regex = r"^I send it (SIGINT|SIGTERM|SIGKILL)$")]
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

/// The whole of stdout, nothing trimmed: the doc string's lines, each ended by a newline, so a trailing field or a missing
/// or extra line fails.
#[then(regex = r"^stdout is exactly:$")]
fn stdout_is_exactly(cli: &mut Cli, step: &Step) {
    assert_eq!(
        cli.last().stdout.replace("\r\n", "\n"),
        format!("{}\n", docstring(step)),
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

#[then(regex = r"^(stdout|stderr) contains these in order:$")]
fn output_in_order(cli: &mut Cli, stream: String, step: &Step) {
    let run = cli.last();
    let output = if stream == "stdout" {
        &run.stdout
    } else {
        &run.stderr
    };
    let mut from = 0;
    for line in docstring(step).lines() {
        let at = output[from..]
            .find(line)
            .unwrap_or_else(|| panic!("`{line}` not found in order: {run:?}"));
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

#[then(regex = r"^stderr is empty$")]
fn stderr_is_empty(cli: &mut Cli) {
    assert_eq!(cli.last().stderr, "", "{:?}", cli.last());
}

#[then(regex = r"^stderr does not contain `(.+)`$")]
fn stderr_lacks(cli: &mut Cli, text: String) {
    assert!(!cli.last().stderr.contains(&text), "{:?}", cli.last());
}

#[then(regex = r"^stdout is the resolved path of the neoc under test$")]
fn stdout_is_neoc(cli: &mut Cli) {
    let neoc = fs::canonicalize(neoc_binary()).unwrap();
    assert_eq!(
        cli.last().stdout.trim(),
        neoc.to_string_lossy(),
        "{:?}",
        cli.last()
    );
}

/// What `ps -o stat= -p <pid>` printed: its standard output and its errors.
fn ps_state(pid: &str) -> (String, String) {
    let out = Command::new("ps")
        .args(["-o", "stat=", "-p", pid])
        .output()
        .unwrap_or_else(|why| panic!("ps could not be started: {why}"));
    (
        String::from_utf8_lossy(&out.stdout).trim().to_owned(),
        String::from_utf8_lossy(&out.stderr).trim().to_owned(),
    )
}

/// Whether a process still runs, from what `ps -o stat= -p <pid>` printed (`stdout`, `stderr`): `Ok(false)` for the two
/// answers of a process that ended, gone (no state, and nothing said) or a zombie (state `Z`); `Ok(true)` for any other
/// state. `ps` that says something on its errors (`BusyBox` has no `-p`) or prints no state for a process that surely
/// runs (`own`: what it prints for this program itself) cannot tell, and that is an error, never an end.
fn still_runs(stdout: &str, stderr: &str, own: impl FnOnce() -> String) -> Result<bool, String> {
    if !stderr.is_empty() {
        return Err(format!("ps failed: {stderr}"));
    }
    if stdout.is_empty() {
        if own().is_empty() {
            return Err(
                "ps prints no state even for this program: it cannot read the process table".into(),
            );
        }
        return Ok(false);
    }
    Ok(!stdout.starts_with('Z'))
}

/// A process the scenario's program started, named by the id it wrote to a file: it has ended (been killed, or exited)
/// within a few seconds. Unix: `ps` gives its state; one that is gone, or a zombie (ended, and not reaped: an orphan
/// in a container whose first process reaps none), has ended; a `ps` that cannot tell fails the step.
#[then(regex = r"^the process whose id is in `([^`]+)` has ended$")]
fn process_has_ended(cli: &mut Cli, path: String) {
    let pid = fs::read_to_string(cli.work().join(&path)).unwrap();
    let pid = pid.trim();
    assert!(
        pid.parse::<u32>().is_ok(),
        "{path} holds no process id: {pid:?}"
    );
    let runs = || {
        let (stdout, stderr) = ps_state(pid);
        still_runs(&stdout, &stderr, || {
            ps_state(&std::process::id().to_string()).0
        })
        .unwrap_or_else(|why| panic!("whether the process {pid} (from {path}) ended: {why}"))
    };
    let started = Instant::now();
    while runs() {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the process {pid} (from {path}) is still running"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[then(regex = r"^the file `([^`]+)` mentions `(.*)`$")]
fn file_mentions(cli: &mut Cli, path: String, text: String) {
    let held = fs::read_to_string(cli.work().join(&path)).unwrap();
    assert!(
        held.contains(&text),
        "{path} does not mention {text}:\n{held}"
    );
}

/// This checkout's `tooling/neoc-types/types` as a zip whose files are under `top`.
fn types_archive(top: &str) -> Vec<u8> {
    let types = PathBuf::from(REPO).join("tooling/neoc-types/types");
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let mut pending = vec![types.clone()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let inside = path
                .strip_prefix(&types)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            writer
                .start_file(
                    format!("{top}/{inside}"),
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
            writer.write_all(&fs::read(&path).unwrap()).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

/// Installs the `neoc-types` package the project's `loom.config.luau` names with the pinned Lute's `lute pkg install`,
/// as a user does, from a stand-in for GitHub on this machine: it serves this checkout's `tooling/neoc-types/types` as
/// the archive of the revision the project pins (`/archive/<rev>.zip`, one top folder, as GitHub lays it out), with the
/// definitions where that revision holds them, and answers anything else with 404. Only the `source` the project names is pointed at it.
#[given(regex = r"^the types package is installed in `([^`]+)` with the pinned Lute$")]
fn types_installed_with_lute(cli: &mut Cli, folder: String) {
    use std::io::{BufRead as _, BufReader};
    let project = cli.work().join(folder);
    let loom_path = project.join("loom.config.luau");
    let loom = fs::read_to_string(&loom_path).unwrap();
    let rev = loom
        .split("rev = \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("loom.config.luau pins a rev")
        .to_owned();
    let source = "https://github.com/flying-dice/neoc";
    assert!(loom.contains(source), "{loom}");
    // where the definitions are inside the package: its root for a release's types tag, `tooling/neoc-types/types`
    // for a development build's commit, as the project's .luaurc says
    let luaurc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(project.join(".luaurc")).unwrap()).unwrap();
    let alias = luaurc["aliases"]["neoc"]
        .as_str()
        .expect("the .luaurc aliases neoc");
    let folder = alias
        .strip_prefix(&format!("./Packages/neoc-types@{rev}"))
        .and_then(|rest| rest.strip_suffix("/neoc"))
        .unwrap_or_else(|| panic!("the neoc alias {alias} is not in the package at {rev}"));
    let top = format!("neoc-types-{rev}{folder}");

    let archive = types_archive(&top);

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let wanted = format!("/archive/{rev}.zip");
    let asked = Arc::new(Mutex::new(Vec::new()));
    let server = {
        let (asked, wanted) = (asked.clone(), wanted.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                if reader.read_line(&mut request).is_err() {
                    continue;
                }
                let path = request.split_whitespace().nth(1).unwrap_or("").to_owned();
                if path == "/stop" {
                    break;
                }
                let mut header = String::new();
                while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
                    header.clear();
                }
                let (status, body): (&str, &[u8]) = if path == wanted {
                    ("200 OK", &archive)
                } else {
                    ("404 Not Found", b"")
                };
                asked.lock().unwrap().push(path);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: application/zip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(body);
            }
        })
    };
    fs::write(
        &loom_path,
        loom.replace(source, &format!("http://{address}")),
    )
    .unwrap();
    let installed = Command::new(pinned_lute())
        .args(["pkg", "install"])
        .current_dir(&project)
        .stdin(Stdio::null())
        .output();
    let _ = std::net::TcpStream::connect(address)
        .and_then(|mut stop| stop.write_all(b"GET /stop HTTP/1.1\r\n\r\n"));
    server.join().unwrap();
    let installed = installed.unwrap();
    assert!(
        installed.status.success(),
        "lute pkg install failed (it asked for {:?}; {wanted} is published):\n{}{}",
        asked.lock().unwrap(),
        String::from_utf8_lossy(&installed.stdout),
        String::from_utf8_lossy(&installed.stderr)
    );
    // back to the project as neoc wrote it
    fs::write(&loom_path, loom).unwrap();
}

/// luau-lsp: on `PATH`, else `~/.local/bin/luau-lsp`. `@needs-luau-lsp` scenarios fail without it, never skip; a lane
/// that does not install it leaves them out by tag.
fn luau_lsp() -> PathBuf {
    let in_folder = |folder: &std::path::Path| {
        ["", ".exe"]
            .iter()
            .map(|ending| folder.join(format!("luau-lsp{ending}")))
            .find(|candidate| candidate.is_file())
    };
    std::env::var_os("PATH")
        .and_then(|path| std::env::split_paths(&path).find_map(|folder| in_folder(&folder)))
        .or_else(|| {
            let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
            in_folder(&PathBuf::from(home).join(".local").join("bin"))
        })
        .unwrap_or_else(|| {
            panic!("this scenario is tagged @needs-luau-lsp and luau-lsp is not installed (looked on PATH and at ~/.local/bin)")
        })
}

/// Runs `luau-lsp analyze` on the `.luau` and `.lua` files of `folder` (and below, leaving out hidden folders and the
/// installed `Packages`), from that folder,
/// with what its `.vscode/settings.json` sets: the platform, the new solver and the definitions files. The project's
/// `.luaurc` is found by luau-lsp itself.
#[when(regex = r"^luau-lsp checks every script in `([^`]+)` with the project's editor settings$")]
fn luau_lsp_checks(cli: &mut Cli, folder: String) {
    let project = cli.work().join(&folder);
    let settings: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(project.join(".vscode").join("settings.json")).unwrap(),
    )
    .unwrap();
    let mut args = vec!["analyze".to_owned(), "--formatter=plain".to_owned()];
    if let Some(platform) = settings["luau-lsp.platform.type"].as_str() {
        args.push(format!("--platform={platform}"));
    }
    if settings["luau-lsp.fflags.enableNewSolver"] == serde_json::Value::Bool(true) {
        args.push("--flag:LuauSolverV2=true".to_owned());
    }
    for (name, file) in settings["luau-lsp.types.definitionFiles"]
        .as_object()
        .into_iter()
        .flatten()
    {
        args.push(format!("--definitions:@{name}={}", file.as_str().unwrap()));
    }
    let mut scripts = Vec::new();
    let mut folders = vec![project.clone()];
    while let Some(dir) = folders.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                if !path.file_name().is_some_and(|name| {
                    name.to_string_lossy().starts_with('.') || name == "Packages"
                }) {
                    folders.push(path);
                }
            } else if path
                .extension()
                .is_some_and(|ending| ending == "luau" || ending == "lua")
            {
                scripts.push(
                    path.strip_prefix(&project)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    scripts.sort();
    assert!(!scripts.is_empty(), "no script in {folder}");
    args.extend(scripts);
    let saved = cli.cwd.replace(project);
    cli.run_path(luau_lsp(), &args);
    cli.cwd = saved;
}

/// The `file:line` of every type or syntax error luau-lsp's plain output reports, in order.
fn type_errors(output: &str) -> Vec<String> {
    output
        .lines()
        .filter(|line| line.contains("TypeError") || line.contains("SyntaxError"))
        .filter_map(|line| {
            let mut parts = line.splitn(3, ':');
            Some(format!("{}:{}", parts.next()?, parts.next()?))
        })
        .collect()
}

#[then(regex = r"^luau-lsp finds type errors at these lines, and no others:$")]
fn luau_lsp_finds(cli: &mut Cli, step: &Step) {
    let expected: Vec<String> = step
        .table
        .as_ref()
        .expect("a table of file:line")
        .rows
        .iter()
        .map(|row| row[0].clone())
        .collect();
    let output = format!("{}{}", cli.last().stdout, cli.last().stderr);
    let mut found = type_errors(&output);
    found.dedup();
    assert_eq!(found, expected, "luau-lsp said:\n{output}");
}

#[then(regex = r"^the file `([^`]+)` does not exist$")]
fn file_missing(cli: &mut Cli, path: String) {
    assert!(!cli.work().join(&path).exists(), "{path} exists");
}

#[then(regex = r"^the file `([^`]+)` holds the line `(.*)`$")]
fn file_holds_line(cli: &mut Cli, path: String, line: String) {
    assert_eq!(
        fs::read_to_string(cli.work().join(path)).unwrap(),
        format!("{line}\n")
    );
}

#[then(regex = r"^the file `([^`]+)` contains `(.*)`$")]
fn file_contains(cli: &mut Cli, path: String, text: String) {
    assert_eq!(fs::read_to_string(cli.work().join(path)).unwrap(), text);
}

#[then(
    regex = r"^the `(neoc|neocloud)` requirements index links to a built-in module contribution template$"
)]
fn contribution_template_is_linked(_: &mut Cli, runtime: String) {
    let requirements = PathBuf::from(REPO)
        .join("crates")
        .join(&runtime)
        .join("requirements");
    let index = fs::read_to_string(requirements.join("index.md")).unwrap();
    let target = index
        .lines()
        .find_map(|line| {
            let (label, link) = line.trim().strip_prefix("- [")?.split_once("](")?;
            let label = label.to_ascii_lowercase();
            let (target, _) = link.split_once(')')?;
            (label.contains("module")
                && label.contains("template")
                && (label.contains("built-in") || label.contains("contribut")))
            .then_some(target)
        })
        .unwrap_or_else(|| {
            panic!("{runtime} requirements index does not link to its contribution template")
        });
    assert!(
        requirements.join(target).is_file(),
        "{runtime} contribution template link points at a missing file: {target}"
    );
}

// ---- Story 030: Lute's own test files, and scripts that must behave as under Lute ----

/// The root of the repository, where `scripts/` and the Lute checkout are.
const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// Lute's source at the pinned release (a submodule): its test files, and what its native modules declare.
fn lute_checkout() -> PathBuf {
    let lute = PathBuf::from(REPO).join("crates/neoc-vm-lute/lute");
    assert!(
        lute.join("tests").is_dir(),
        "the Lute checkout is missing; run: git submodule update --init crates/neoc-vm-lute/lute"
    );
    lute
}

/// The driver that runs one of Lute's test files: `scripts/lute-tests.driver.luau`, which the scoreboard
/// (`scripts/lute-tests.luau`) reads too, so there is one driver. `@FILE@` is the test file under `tests/`, less `.luau`.
const LUTE_DRIVER: &str = include_str!("../../../scripts/lute-tests.driver.luau");

/// Every native module Lute offers, as `NEOC_ALLOW` names them: one per file of Lute's `definitions` folder
/// (`net/client.luau` is `@lute/net/client`, `net/init.luau` is `@lute/net`), as the scoreboard grants them.
fn lute_modules() -> String {
    fn collect(dir: &std::path::Path, prefix: &str, names: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                collect(&path, &format!("{prefix}{stem}/"), names);
            } else if path.extension().is_some_and(|ext| ext == "luau") {
                names.push(if stem == "init" {
                    format!("@lute/{}", prefix.trim_end_matches('/'))
                } else {
                    format!("@lute/{prefix}{stem}")
                });
            }
        }
    }
    let mut names = Vec::new();
    collect(&lute_checkout().join("definitions"), "", &mut names);
    names.sort();
    names.join(",")
}

#[when(regex = r"^I check Lute's test file `([^`]+)` on neoc$")]
fn run_lute_test_file(cli: &mut Cli, file: String) {
    // Lute has no permission model, so the run grants every `@lute/*` module, to neoc and to every neoc a test starts.
    cli.env.push(("NEOC_ALLOW".into(), lute_modules()));
    cli.cwd = Some(lute_checkout());
    let driver = LUTE_DRIVER.replace("@FILE@", &file);
    cli.run(
        "neoc",
        &["run".into(), "--no-prompt".into(), "-e".into(), driver],
    );
}

#[then(regex = r"^Lute's reporter shows every case passed$")]
fn reporter_shows_all_passed(cli: &mut Cli) {
    let report = flat(&cli.last().stdout);
    let count = |label: &str| -> Option<u32> {
        let rest = report.split(label).nth(1)?;
        rest.split_whitespace().next()?.parse().ok()
    };
    assert!(
        count("Passed:").is_some_and(|passed| passed > 0) && count("Failed:") == Some(0),
        "{:?}",
        cli.last()
    );
}

/// The full names `reporter.simple` lists under `Failed Tests (n):`, each after its `❌`, and the `n` it counts.
fn reported_failures(stdout: &str) -> (Vec<String>, Option<usize>) {
    // the reporter colours its lines when it thinks it can: drop the escape sequences
    let mut plain = String::new();
    let mut chars = stdout.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            chars.by_ref().find(char::is_ascii_alphabetic);
        } else {
            plain.push(c);
        }
    }
    let lines: Vec<&str> = plain.lines().map(str::trim).collect();
    let Some(heading) = lines
        .iter()
        .position(|line| line.starts_with("Failed Tests (") && line.ends_with("):"))
    else {
        return (Vec::new(), None);
    };
    let counted = lines[heading]
        .trim_start_matches("Failed Tests (")
        .trim_end_matches("):")
        .parse()
        .ok();
    let names = lines[heading + 1..]
        .iter()
        .filter_map(|line| line.strip_prefix('❌'))
        .map(|name| name.trim().to_owned())
        .collect();
    (names, counted)
}

#[then(regex = r"^Lute's reporter shows these cases failed, and no others:$")]
fn reporter_shows_failed(cli: &mut Cli, step: &Step) {
    let (names, counted) = reported_failures(&cli.last().stdout);
    let expected: Vec<String> = docstring(step)
        .lines()
        .map(|line| line.trim().to_owned())
        .collect();
    assert_eq!(names, expected, "{:?}", cli.last());
    assert_eq!(counted, Some(expected.len()), "{:?}", cli.last());
}

#[then(regex = r"^Lute's reporter shows (\d+) cases passed$")]
fn reporter_shows_passed(cli: &mut Cli, passed: u32) {
    let report = flat(&cli.last().stdout);
    let count = report
        .split("Passed:")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse::<u32>().ok());
    assert_eq!(count, Some(passed), "{:?}", cli.last());
}

/// The pinned Lute that runs the repository's Luau tooling: Lute v1.0.0's release binary, checked against the digest
/// `scripts/lute.sh` pins (`scripts/lute.ps1` on Windows), which fetches it once and prints where it is cached. It is
/// the independent runner of the scoreboard, which judges neoc. `@needs-lute` scenarios fail, never skip, when it cannot
/// be fetched or run; a lane without the network leaves them out by tag.
fn pinned_lute() -> PathBuf {
    static LUTE: std::sync::OnceLock<Result<PathBuf, String>> = std::sync::OnceLock::new();
    LUTE.get_or_init(|| {
        let scripts = PathBuf::from(REPO).join("scripts");
        let mut script = if cfg!(windows) {
            let mut command = Command::new("powershell");
            command
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                ])
                .arg(scripts.join("lute.ps1"));
            command
        } else {
            let mut command = Command::new("sh");
            command.arg(scripts.join("lute.sh"));
            command
        };
        let fetched = script
            .arg("--path")
            .stdin(Stdio::null())
            .output()
            .map_err(|why| format!("the pinned-Lute script could not be started: {why}"))?;
        if !fetched.status.success() {
            return Err(format!(
                "the pinned-Lute script failed ({}): {}",
                fetched.status,
                String::from_utf8_lossy(&fetched.stderr).trim()
            ));
        }
        let lute = PathBuf::from(String::from_utf8_lossy(&fetched.stdout).trim());
        let version = Command::new(&lute)
            .arg("--version")
            .stdin(Stdio::null())
            .output()
            .map_err(|why| format!("{} could not be started: {why}", lute.display()))?;
        let said = String::from_utf8_lossy(&version.stdout);
        if !version.status.success() || said.trim() != "1.0.0" {
            return Err(format!(
                "{} --version said {:?} ({}), not 1.0.0",
                lute.display(),
                said.trim(),
                version.status
            ));
        }
        Ok(lute)
    })
    .clone()
    .unwrap_or_else(|why| {
        panic!("this scenario is tagged @needs-lute and the pinned Lute is not available: {why}")
    })
}

/// `lute run <script>` with the pinned Lute ([`pinned_lute`]), in the scenario's folder, as `I run neoc run` runs neoc,
/// for a `@needs-lute` scenario that pins what Lute itself answers.
#[when(regex = r"^the pinned Lute runs `([^`]+)`$")]
fn run_pinned_lute(cli: &mut Cli, script: String) {
    cli.run_path(pinned_lute(), &["run".to_string(), script]);
}

/// The modules the scoreboard itself loads, granted when neoc runs it (Lute has no permission model).
const SCOREBOARD_GRANTS: &str = "@lute/fs,@lute/process,@lute/system,@lute/task";

/// The scoreboard script and the arguments that point it at its own fixtures with the `neoc` under test, then `args`.
fn scoreboard_args(args: &str) -> (String, Vec<String>) {
    let scripts = PathBuf::from(REPO).join("scripts");
    let mut all = vec![
        "--neoc".into(),
        neoc_binary().to_string_lossy().into_owned(),
        "--root".into(),
        scripts
            .join("lute-tests.fixtures")
            .to_string_lossy()
            .into_owned(),
    ];
    all.extend(words(args));
    let script = scripts
        .join("lute-tests.luau")
        .to_string_lossy()
        .into_owned();
    (script, all)
}

#[when(regex = r"^I check the Lute scoreboard on its own fixtures(?: with `(.*)`)?$")]
fn run_scoreboard(cli: &mut Cli, args: String) {
    let (script, rest) = scoreboard_args(&args);
    // through the launcher, as CI and the coverage script run it: it checks that the run ended with its completion
    // record (a defensive check: Lute has been shown to end a run early with status 0,
    // .issues/lute/a-child-vm-call-can-end-the-run-early.md), and strips the record from what it prints. Windows has no
    // such launcher yet (scripts/lute.ps1) and runs the pinned binary itself.
    if cfg!(windows) {
        let mut all = vec!["run".into(), script];
        all.extend(rest);
        cli.run_path(pinned_lute(), &all);
    } else {
        let launcher = PathBuf::from(REPO).join("scripts").join("lute.sh");
        let mut all = vec![
            launcher.to_string_lossy().into_owned(),
            "run".into(),
            script,
        ];
        all.extend(rest);
        cli.run_path(PathBuf::from("sh"), &all);
    }
}

/// Runs the scoreboard under the pinned Lute, then the same script unchanged under neoc (the run options give it the
/// grants Lute does not ask for), so the two can be compared.
#[when(
    regex = r"^I check the Lute scoreboard on its own fixtures with `(.*)`, under Lute and under neoc$"
)]
fn run_scoreboard_on_both(cli: &mut Cli, args: String) {
    run_scoreboard(cli, args.clone());
    cli.lute = cli.run.take();
    let (script, rest) = scoreboard_args(&args);
    let mut all = vec![
        "run".into(),
        "--no-prompt".into(),
        "--allow".into(),
        SCOREBOARD_GRANTS.into(),
        script,
    ];
    all.extend(rest);
    cli.run_path(neoc_binary(), &all);
}

/// Lute's own image, by tag and digest (the tag is Lute's release; the digest is the image `1.0.0` pointed at when
/// this was pinned, so a moved tag cannot change what the oracle is).
const LUTE_IMAGE: &str = "ghcr.io/luau-lang/lute:1.0.0@sha256:fd2491ac0de9b32d4a3226a1eaf60772674d8594f46f2817177f6b932933af61";

/// Docker is required by `@needs-docker` scenarios: a missing or stopped Docker fails them, never skips them.
/// The image is pulled once if it is not there yet.
fn ensure_lute_image() {
    static READY: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    READY.get_or_init(|| {
        let docker = |args: &[&str]| {
            Command::new("docker")
                .args(args)
                .stdin(Stdio::null())
                .output()
                .unwrap_or_else(|why| {
                    panic!("this scenario is tagged @needs-docker and Docker could not be started: {why}")
                })
        };
        assert!(
            docker(&["version", "--format", "{{.Server.Version}}"]).status.success(),
            "this scenario is tagged @needs-docker and the Docker daemon is not running"
        );
        if !docker(&["image", "inspect", LUTE_IMAGE]).status.success() {
            let pulled = docker(&["pull", LUTE_IMAGE]);
            assert!(
                pulled.status.success(),
                "could not pull {LUTE_IMAGE}: {}",
                String::from_utf8_lossy(&pulled.stderr)
            );
        }
    });
}

#[given(regex = r"^the example script `([^`]+)` from the Lute compatibility examples$")]
fn example_script(cli: &mut Cli, name: String) {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("features/lute")
        .join(&name);
    cli.write(&name, &fs::read_to_string(source).unwrap());
}

/// `neoc run --no-prompt <script> <arguments>`, then `lute run <script> <arguments>` in Lute's image: every argument
/// after the script is the script's under both (decision 037).
#[when(regex = r"^I compare the script `([^`]+)` under neoc and under Lute with arguments `(.*)`$")]
fn compare_with_lute(cli: &mut Cli, script: String, arguments: String) {
    ensure_lute_image();
    let arguments = words(&arguments);
    let mut neoc = vec!["run".to_string(), "--no-prompt".into(), script.clone()];
    neoc.extend(arguments.iter().cloned());
    cli.run("neoc", &neoc);
    let neoc_run = cli.run.take();
    // The container runs as the caller, so what it writes to the scratch folder can be removed with it.
    let id = |flag: &str| {
        let out = Command::new("id").arg(flag).output().unwrap().stdout;
        String::from_utf8_lossy(&out).trim().to_string()
    };
    let mut lute = vec![
        "run".to_string(),
        "--rm".into(),
        "--user".into(),
        format!("{}:{}", id("-u"), id("-g")),
        "-v".into(),
        format!("{}:/work", cli.work().join(&cli.folder).display()),
        "-w".into(),
        "/work".into(),
        LUTE_IMAGE.into(),
        "run".into(),
        script,
    ];
    lute.extend(arguments);
    cli.run_path(PathBuf::from("docker"), &lute);
    cli.lute = cli.run.take();
    cli.run = neoc_run;
}

#[given(regex = r"^the container runs as the user `([^`]+)`$")]
fn container_user(cli: &mut Cli, user: String) {
    cli.container.options.extend(["--user".into(), user]);
}

#[given(regex = r"^the container's programs start without `([^`]+)`$")]
fn container_unset(cli: &mut Cli, name: String) {
    cli.container.unset.push(name);
}

/// The container's programs run under `ulimit -v`, so an allocation beyond it fails with an error, as under a sandbox
/// that limits the address space, instead of the kernel killing the process.
#[given(regex = r"^the container's programs may map at most `(\d+)` KiB of address space$")]
fn container_address_space(cli: &mut Cli, kib: u64) {
    cli.container.address_space = Some(kib);
    // Bound runtime startup as well: on a many-core host Tokio reserves a stack for every
    // available CPU before the script can exercise the password hash's allocation failure.
    cli.container.options.push("--cpus=1".into());
}

/// Options `docker create` takes (`--cpus=2`, `-v /dev/null:/proc/uptime:ro`), for a limit or a mount the system sets.
#[given(regex = r"^the container is created with the options `([^`]+)`$")]
fn container_options(cli: &mut Cli, options: String) {
    cli.container.options.extend(words(&options));
}

/// A seccomp filter refuses the call with `EPERM`, as a sandbox's policy does.
#[given(regex = r"^the container's system refuses the call `([^`]+)`$")]
fn container_refuses(cli: &mut Cli, call: String) {
    cli.container.refused.push(call);
}

/// `neoc run --no-prompt <script>` and `lute run <script>`, each in a container of Lute's image set up as the scenario
/// says: the neoc under test, a Linux build, is copied into its container, so this runs on Linux hosts alone.
#[when(regex = r"^I compare the script `([^`]+)` under neoc and under Lute in Lute's image$")]
fn compare_in_lute_image(cli: &mut Cli, script: String) {
    ensure_lute_image();
    let neoc = ["neoc", "run", "--no-prompt", &script].map(String::from);
    cli.run = Some(in_lute_image(cli, Some(neoc_binary()), &neoc));
    cli.lute = Some(in_lute_image(
        cli,
        None,
        &["lute", "run", &script].map(String::from),
    ));
}

/// `neoc run --no-prompt <script>` alone, in a container of Lute's image set up as the scenario says: for a case where
/// Lute has a bug of its own (logged in `.issues/lute/`), so the scenario checks neoc's answer and compares nothing.
#[when(regex = r"^neoc runs the script `([^`]+)` in Lute's image$")]
fn run_in_lute_image(cli: &mut Cli, script: String) {
    ensure_lute_image();
    let neoc = ["neoc", "run", "--no-prompt", &script].map(String::from);
    cli.run = Some(in_lute_image(cli, Some(neoc_binary()), &neoc));
}

/// The seccomp filter of the scenario's containers, when it refuses calls: a profile, outside the scenario's folder,
/// that allows every call but those, which it answers with `EPERM`.
fn seccomp_filter(cli: &Cli) -> Option<PathBuf> {
    if cli.container.refused.is_empty() {
        return None;
    }
    let names: Vec<String> = cli
        .container
        .refused
        .iter()
        .map(|name| format!("\"{name}\""))
        .collect();
    let filter = cli.root.path().join("seccomp.json");
    fs::write(
        &filter,
        format!(
            r#"{{"defaultAction":"SCMP_ACT_ALLOW","syscalls":[{{"names":[{}],"action":"SCMP_ACT_ERRNO","errnoRet":1}}]}}"#,
            names.join(",")
        ),
    )
    .unwrap();
    Some(filter)
}

/// Runs `command` in a new container of Lute's image, set up as [`Cli::container`] says, in `/tmp/work`, which holds a
/// copy of the scenario's folder, with the scenario's environment variables, and with `neoc` copied in as
/// `/usr/local/bin/neoc` when given. Files go in and out with `docker cp`, which works wherever the Docker client runs
/// (in a container too), where a mount names a path on the daemon's side. An instrumented neoc writes its profile in
/// the container, and it is copied back beside the profiles of the neoc runs on the host, so the black box counts it.
fn in_lute_image(cli: &Cli, neoc: Option<PathBuf>, command: &[String]) -> Run {
    let docker = |args: &[String]| {
        Command::new("docker")
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap_or_else(|why| panic!("Docker could not be started: {why}"))
    };
    let mut create: Vec<String> = ["create", "--entrypoint", "env", "-w", "/tmp/work"]
        .map(String::from)
        .into();
    create.extend(cli.container.options.iter().cloned());
    if let Some(filter) = seccomp_filter(cli) {
        create.extend([
            "--security-opt".into(),
            format!("seccomp={}", filter.display()),
        ]);
    }
    for (name, value) in &cli.env {
        create.extend(["-e".into(), format!("{name}={value}")]);
    }
    let profile = std::env::var_os("LLVM_PROFILE_FILE")
        .map(PathBuf::from)
        .filter(|_| neoc.is_some());
    if let Some(file) = &profile {
        // neoc is process 1 in every container, so the pattern's `%p` alone would give each run the same name, and
        // each copy back would replace the last: the name says which run of this suite it is
        static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let run = RUN.fetch_add(1, Ordering::SeqCst);
        let name = file.file_name().unwrap().to_string_lossy();
        create.extend([
            "-e".into(),
            format!(
                "LLVM_PROFILE_FILE=/tmp/neoc-profile/container-{}-{run}-{name}",
                std::process::id()
            ),
        ]);
    }
    create.push(LUTE_IMAGE.into());
    for name in &cli.container.unset {
        create.extend(["-u".into(), name.clone()]);
    }
    if let Some(kib) = cli.container.address_space {
        create.extend(
            ["sh", "-c", &format!("ulimit -v {kib} && exec \"$@\""), "sh"].map(String::from),
        );
    }
    create.extend(command.iter().cloned());
    let created = docker(&create);
    assert!(
        created.status.success(),
        "docker create: {}",
        String::from_utf8_lossy(&created.stderr)
    );
    let id = String::from_utf8_lossy(&created.stdout).trim().to_owned();
    let copy = |from: String, to: String| {
        let copied = docker(&["cp".into(), "-q".into(), from.clone(), to]);
        assert!(
            copied.status.success(),
            "docker cp {from}: {}",
            String::from_utf8_lossy(&copied.stderr)
        );
    };
    copy(
        format!("{}/.", cli.work().join(&cli.folder).display()),
        format!("{id}:/tmp/work"),
    );
    if let Some(neoc) = &neoc {
        copy(
            neoc.display().to_string(),
            format!("{id}:/usr/local/bin/neoc"),
        );
    }
    let ran = output_within(
        Command::new("docker").args(["start", "-a", &id]),
        None,
        cli.deadline,
    );
    if let Some(dir) = profile.as_ref().and_then(|file| file.parent()) {
        // none when the profile could not be written: the report then misses the lines, which the gate shows
        let _ = docker(&[
            "cp".into(),
            "-q".into(),
            format!("{id}:/tmp/neoc-profile/."),
            dir.display().to_string(),
        ]);
    }
    let _ = docker(&["rm".into(), "-f".into(), id]);
    let out = ran.unwrap_or_else(|why| {
        panic!(
            "scenario \"{}\": {why}: {command:?} in Lute's image",
            cli.scenario
        )
    });
    Run {
        status: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

#[then(regex = r"^Lute exits with status (\d+)$")]
fn lute_exits_with(cli: &mut Cli, status: i32) {
    assert_eq!(lute_run(cli).status, status, "Lute: {:?}", lute_run(cli));
}

fn lute_run(cli: &Cli) -> &Run {
    cli.lute
        .as_ref()
        .expect("a scenario runs a script under Lute before it compares")
}

#[then(regex = r"^both exit with status (\d+)$")]
fn both_exit_with(cli: &mut Cli, status: i32) {
    // both runs, whichever fails: a failure names the status each had, and what each printed
    let (neoc, lute) = (cli.last(), lute_run(cli));
    assert!(
        lute.status == status && neoc.status == status,
        "both should exit with status {status}: neoc {neoc:?} / Lute {lute:?}"
    );
}

#[then(regex = r"^both print the same, non-empty stdout$")]
fn both_print_same_stdout(cli: &mut Cli) {
    let (neoc, lute) = (cli.last(), lute_run(cli));
    assert!(
        !lute.stdout.trim().is_empty(),
        "Lute printed nothing: {lute:?}"
    );
    assert_eq!(
        neoc.stdout, lute.stdout,
        "stdout differs: neoc {neoc:?} / Lute {lute:?}"
    );
}

#[then(regex = r"^both print the same stderr$")]
fn both_print_same_stderr(cli: &mut Cli) {
    let (neoc, lute) = (cli.last(), lute_run(cli));
    assert_eq!(
        neoc.stderr, lute.stderr,
        "stderr differs: neoc {neoc:?} / Lute {lute:?}"
    );
}

#[then(regex = r"^both report `(.+)` on stderr$")]
fn both_report_on_stderr(cli: &mut Cli, text: String) {
    for (who, run) in [("neoc", cli.last()), ("Lute", lute_run(cli))] {
        assert!(
            run.stderr.contains(&text),
            "{who} did not report `{text}`: {run:?}"
        );
    }
}

/// The folders this suite runs: neoc's own `features/`, then the `features/` folder of each runtime crate (every crate
/// under `crates/neoc-vm*`, found by its `Cargo.toml`: the engine, `std:*`, `lib:*` and `@lute/*`, which this binary
/// links). A runtime crate's features document its module's capabilities as user stories and run here, against the
/// built binary, like any other; nothing but the folder itself decides that they run. The `features/` folders of other
/// crates belong to other runners (Karate, the module kit).
fn feature_folders() -> Vec<PathBuf> {
    let crates = PathBuf::from(REPO).join("crates");
    let children = |dir: &std::path::Path| -> Vec<PathBuf> {
        fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_dir())
            .collect()
    };
    let mut pending: Vec<PathBuf> = children(&crates)
        .into_iter()
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("neoc-vm"))
        })
        .collect();
    let mut folders = Vec::new();
    while let Some(dir) = pending.pop() {
        if dir.join("Cargo.toml").is_file() {
            if dir.join("features").is_dir() {
                folders.push(dir.join("features"));
            }
        } else {
            // a group of crates, one per folder (`neoc-vm-lib/<m>`, `neoc-vm-lute-native/<m>`)
            pending.extend(children(&dir));
        }
    }
    folders.sort();
    folders.insert(
        0,
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("features"),
    );
    folders
}

/// cucumber's own parser over each of [`feature_folders`], in turn. An `--input` on the command line replaces them, as
/// it replaces the one folder of the stock parser: a feature file, a folder of them, or a glob (an absolute glob runs
/// one crate's features alone).
struct Folders;

/// `--input`, as [`cucumber::parser::basic::Cli`] reads it, except that the value may also be a plain path. The stock
/// option takes a glob only, and a glob that names one file literally matches nothing (NEOC-722).
#[derive(Clone, Debug, Default, clap::Args)]
#[group(skip)]
struct Input {
    /// A feature file, a folder of feature files, or a glob pattern to look for feature files with. If not specified,
    /// runs the `features/` folder of neoc and of every runtime crate.
    #[arg(
        id = "input",
        long = "input",
        short = 'i',
        value_name = "file|folder|glob",
        global = true,
        value_parser = input_value
    )]
    features: Option<String>,
}

/// An `--input` value: a path that exists as it is, or else a valid glob.
fn input_value(value: &str) -> Result<String, String> {
    if std::path::Path::new(value).exists() {
        return Ok(value.to_owned());
    }
    value
        .parse::<cucumber::parser::basic::Walker>()
        .map(|_| value.to_owned())
        .map_err(|error| error.to_string())
}

impl cucumber::Parser<Vec<PathBuf>> for Folders {
    type Cli = Input;
    type Output = futures::stream::Iter<
        std::vec::IntoIter<cucumber::parser::Result<cucumber::gherkin::Feature>>,
    >;

    fn parse(self, folders: Vec<PathBuf>, cli: Self::Cli) -> Self::Output {
        let basic = cucumber::parser::basic::Cli::default;
        match cli.features {
            // the stock parser reads a file, or walks a folder for `*.feature`, when it is handed the path itself
            Some(path) if std::path::Path::new(&path).exists() => {
                cucumber::parser::Basic::new().parse(PathBuf::from(path), basic())
            }
            Some(glob) => cucumber::parser::Basic::new().parse(
                PathBuf::new(),
                cucumber::parser::basic::Cli {
                    features: Some(
                        glob.parse()
                            .expect("`input_value` accepts only a valid glob"),
                    ),
                },
            ),
            None => futures::stream::iter(
                folders
                    .into_iter()
                    .flat_map(|folder| {
                        cucumber::parser::Basic::new()
                            .parse(folder, basic())
                            .into_inner()
                    })
                    .collect::<Vec<_>>(),
            ),
        }
    }
}

/// The options cucumber reads from a command line, for the runner and writer this suite uses.
type Options =
    cucumber::cli::Opts<Input, cucumber::runner::basic::Cli, cucumber::writer::basic::Cli>;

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
        Cli::cucumber::<PathBuf>()
            .with_parser(Folders)
            .fail_on_skipped()
            .before(|_, _, scenario, cli| {
                STARTED.fetch_add(1, Ordering::SeqCst);
                cli.scenario.clone_from(&scenario.name);
                if scenario.tags.iter().any(|tag| tag == "slow") {
                    cli.deadline = SLOW_DEADLINE;
                }
                async {}.boxed_local()
            })
            .with_cli(options)
            .filter_run(feature_folders(), selected),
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
    let (ran, failed) = run_features(
        Some(&["features", "--tags", "@ac-10"]),
        runs_on_this_platform,
    );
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
    let neoc = neoc_binary();
    let started = Instant::now();
    let timed_out = output_within(
        Command::new(neoc)
            .args(["run", "hang.luau"])
            .current_dir(work.path()),
        None,
        Duration::from_secs(1),
    );
    assert!(
        timed_out.is_err_and(|why| why.contains("deadline")) && started.elapsed() < DEADLINE,
        "a program that does not end must be killed at its deadline"
    );
}

/// `--input` selects a feature file by its plain path, absolute or relative, as well as a folder or a glob (NEOC-722). The
/// parser alone: no scenario runs.
///
/// It works on a fixture of its own, in a folder whose name is a glob (`neoc{old,new}`), and never reads the checkout's
/// path or the working directory's, so where the repository sits cannot fail a run that is otherwise valid. The inputs
/// are lexical paths, as a person types them. What the parser returns is lexical for a glob and canonical for a path (on
/// Windows, canonical is the verbatim `\\?\D:\...`), so both sides are canonicalized before they are compared.
///
/// A failing probe warns and the run goes on to the requested selection, whatever the checkout's path is; with
/// `NEOC_FEATURES_SELFCHECK` set (CI sets it) it fails the run instead.
fn check_the_input() {
    // CI sets this: there a failing probe is fatal, so a plain path or a glob that selects the wrong file, or none,
    // cannot pass. Everywhere else it warns and the run goes on to the requested selection.
    let fatal = std::env::var_os(SELFCHECK).is_some();
    let report = |why: &str| {
        eprintln!(
            "warning: the `--input` probe failed{}: {why} (temp folder {})",
            if fatal {
                ""
            } else {
                ", and the run goes on to the requested selection"
            },
            std::env::temp_dir().display()
        );
        assert!(!fatal, "the `--input` probe failed with {SELFCHECK} set");
    };
    let root = match TempDir::new() {
        Ok(root) => root,
        Err(error) => return report(&format!("no fixture folder: {error}")),
    };
    // a folder named like a glob holds the files that are selected by path; a plain one holds those a glob selects
    let feature = "Feature: f\n  Scenario: s\n    Given a step\n";
    for folder in ["neoc{old,new}/features", "features"] {
        let folder = root.path().join(folder);
        let made = fs::create_dir_all(&folder).and_then(|()| {
            ["030-a.feature", "040-b.feature"]
                .iter()
                .try_for_each(|name| fs::write(folder.join(name), feature))
        });
        if let Err(error) = made {
            return report(&format!("no fixture in {}: {error}", folder.display()));
        }
    }
    // the probe runs in a child that starts in the fixture, so its relative paths are relative to a folder this test
    // controls, whatever the working directory and the checkout's path are
    match Command::new(std::env::current_exe().unwrap_or_default())
        .arg(CHILD_INPUT)
        .current_dir(root.path())
        .output()
    {
        Ok(output) if output.status.success() => {}
        Ok(output) => report(&format!(
            "{} in {}",
            String::from_utf8_lossy(&output.stderr).trim(),
            root.path().display()
        )),
        Err(error) => report(&format!("the probe did not start: {error}")),
    }
}

/// The probe itself, run by [`check_the_input`] in a child whose working directory is the fixture. Every input but one
/// is relative to it; a glob is the plain `features` folder's, since a glob's literal prefix is read as a pattern too.
fn probe_the_input() {
    let canonical = |path: &std::path::Path| path.canonicalize().unwrap();
    let selected = |input: &str| -> Vec<PathBuf> {
        let options = without_environment(&["features", "--input", input]);
        cucumber::Parser::parse(Folders, Vec::new(), options.parser)
            .into_inner()
            .map(|feature| canonical(&feature.unwrap().path.unwrap()))
            .collect()
    };
    let (lexical, plain) = ("neoc{old,new}/features", "features");
    let file = canonical(&PathBuf::from(lexical).join("030-a.feature"));
    let folder = canonical(&PathBuf::from(lexical));
    let absolute = file.to_string_lossy().into_owned();
    for (kind, input) in [
        ("an absolute", absolute.as_str()),
        ("a relative", "neoc{old,new}/features/030-a.feature"),
    ] {
        assert_eq!(
            selected(input),
            std::slice::from_ref(&file),
            "{kind} file path ({input}) selects that file alone"
        );
    }
    let whole = selected(lexical);
    assert!(
        whole.len() == 2
            && whole.contains(&file)
            && whole.iter().all(|path| path.starts_with(&folder)),
        "a relative folder selects every feature file in it: {whole:?}"
    );
    let glob = selected(&format!("{plain}/030-*.feature"));
    assert!(
        glob == [canonical(&PathBuf::from(plain).join("030-a.feature"))],
        "a relative glob still selects what it matches: {glob:?}"
    );
    assert!(
        selected(&format!("{plain}/no-such-*.feature")).is_empty(),
        "a glob that matches nothing selects nothing (the guards then refuse the run)"
    );
}

/// The environment variable that makes a failing `--input` probe fatal; CI sets it.
const SELFCHECK: &str = "NEOC_FEATURES_SELFCHECK";

/// Marks the child that runs [`probe_the_input`] in a fixture folder.
const CHILD_INPUT: &str = "--child-input-only";

/// The probe of `the process whose id is in <file> has ended` takes only a gone process or a zombie for an end: a `ps`
/// that failed (`BusyBox` rejects `-p`) or cannot read the process table fails the step instead.
fn check_the_process_probe() {
    let own = || String::from("Ss");
    assert_eq!(still_runs("S", "", own), Ok(true));
    assert_eq!(still_runs("R+", "", own), Ok(true));
    assert_eq!(still_runs("Z+", "", own), Ok(false), "a zombie has ended");
    assert_eq!(
        still_runs("", "", own),
        Ok(false),
        "a process gone has ended"
    );
    assert!(
        still_runs("", "ps: unrecognized option: p", own).is_err(),
        "a ps that rejected its options cannot tell"
    );
    assert!(
        still_runs("", "", String::new).is_err(),
        "a ps that sees no process, not even this one, cannot tell"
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
        // the check is about the flag alone: a caller's tag filter (CI's lanes set one) would clash with `--name`
        .env_remove("CUCUMBER_FILTER_TAGS")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success()
            && stdout
                .lines()
                .any(|line| line.ends_with(" scenarios ran") && !line.starts_with("0 ")),
        "an ambient guard-only flag made the run skip its scenarios: {stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Whether the platform's tags let a scenario run here (`@unix`, `@macos`, `@linux`, `@windows`, `@needs-docker`).
fn runs_on_this_platform(
    feature: &cucumber::gherkin::Feature,
    rule: Option<&cucumber::gherkin::Rule>,
    scenario: &Scenario,
) -> bool {
    let unix = cfg!(unix);
    feature
        .tags
        .iter()
        .chain(rule.iter().flat_map(|rule| &rule.tags))
        .chain(&scenario.tags)
        .all(|tag| match tag.as_str() {
            "unix" | "needs-docker" => unix,
            "macos" => cfg!(target_os = "macos"),
            "linux" => cfg!(target_os = "linux"),
            "windows" => cfg!(windows),
            _ => true,
        })
}

/// Runs the features this process was asked for, on top of the platform filter: how many scenarios ran.
fn run_the_suite() -> usize {
    // `@unix` scenarios use what only Unix has (file names with a colon, `.so` paths, the compiled executable's name).
    // `@needs-docker` scenarios run Lute's Linux image, so they run where Docker runs Linux containers: Unix hosts.
    // They, the `@needs-lute` ones (the pinned Lute, fetched by `scripts/lute.sh`) and the `@needs-luau-lsp` ones (story
    // 032's type checks) fail when their tool is missing; a lane without it leaves them out by tag
    // (`'not @needs-docker and not @needs-luau-lsp'` in CI's macOS lane, and `not @needs-lute` as well in its Windows lane). `@macos`, `@linux` and `@windows` scenarios check what only
    // that system answers (how it names a program deleted while it runs), and run on it alone. A tag on the Feature or
    // the Rule counts for each scenario under it, as it does in a `--tags` expression.
    let (ran, failed) = run_features(None, move |feature, rule, scenario| {
        check_lute_bug_scenario(feature, rule, scenario);
        runs_on_this_platform(feature, rule, scenario)
    });
    let problems = LUTE_BUG_PROBLEMS.lock().unwrap();
    assert!(
        problems.is_empty(),
        "every @lute-bug scenario must cite a bug logged in .issues/lute/: {problems:#?}"
    );
    drop(problems);
    assert!(!failed, "the features failed");
    assert!(
        selection_is_valid(ran),
        "no scenario ran: nothing matched the features, name or tags given"
    );
    ran
}

/// Where the comment, tag and blank lines that sit above the line holding `at` begin: they belong to what follows.
fn with_lines_above(source: &str, at: usize) -> usize {
    let mut start = source[..at.min(source.len())]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    while start > 0 {
        let above = source[..start - 1].rfind('\n').map_or(0, |i| i + 1);
        let line = source[above..start].trim();
        if line.is_empty() || line.starts_with('@') || line.starts_with('#') {
            start = above;
        } else {
            break;
        }
    }
    start
}

/// `end`, moved back over the trailing comment, tag and blank lines: they belong to what follows.
fn without_lines_below(source: &str, start: usize, end: usize) -> usize {
    let mut end = end.min(source.len()).max(start);
    while end > start {
        let line_start = source[..end]
            .trim_end_matches('\n')
            .rfind('\n')
            .map_or(0, |i| i + 1)
            .max(start);
        let line = source[line_start..end].trim();
        if line.is_empty() || line.starts_with('@') || line.starts_with('#') {
            end = line_start;
        } else {
            break;
        }
    }
    end
}

/// The text a `@lute-bug` scenario may cite in: its own lines, from its comments and tags down to just before the next
/// scenario's. For an expanded Scenario Outline row that is the outline's own text and the Examples block the row
/// came from, never a sibling block (`scenario.span` covers the whole outline; `scenario.examples` holds the one block).
fn scenario_text(scenario: &Scenario, source: &str) -> String {
    let start = with_lines_above(source, scenario.span.start);
    let slice =
        |from: usize, to: usize| source[from..without_lines_below(source, from, to)].to_string();
    let [active] = scenario.examples.as_slice() else {
        return slice(start, scenario.span.end);
    };
    // the outline's text ends where its first Examples block (with the comments and tags above it) begins
    let outline =
        cucumber::gherkin::Feature::parse(source, cucumber::gherkin::GherkinEnv::default())
            .ok()
            .and_then(|feature| {
                let rules = feature.rules.into_iter().flat_map(|rule| rule.scenarios);
                feature
                    .scenarios
                    .into_iter()
                    .chain(rules)
                    .find(|s| s.span.start == scenario.span.start)
            });
    let first_block = outline
        .iter()
        .flat_map(|outline| &outline.examples)
        .map(|block| with_lines_above(source, block.span.start))
        .chain([with_lines_above(source, active.span.start)])
        .min()
        .unwrap_or(start);
    let block = with_lines_above(source, active.span.start);
    format!(
        "{}\n{}",
        slice(start, first_block),
        slice(block, active.span.end)
    )
}

/// Why a scenario tagged `@lute-bug` (on itself, its Rule or its Feature: the tags Cucumber applies) is not allowed:
/// it must cite a `.issues/lute/<file>.md` that `exists`, in its own text or comments, or in the description of the
/// Feature or Rule that carries the tag. `source` is the text of the feature file the scenario was parsed from.
fn lute_bug_problem(
    feature: &cucumber::gherkin::Feature,
    rule: Option<&cucumber::gherkin::Rule>,
    scenario: &Scenario,
    source: &str,
    exists: &dyn Fn(&str) -> bool,
) -> Option<String> {
    let tagged = |tags: &[String]| tags.iter().any(|tag| tag == "lute-bug");
    let (on_feature, on_rule) = (tagged(&feature.tags), rule.is_some_and(|r| tagged(&r.tags)));
    if !(on_feature || on_rule || tagged(&scenario.tags)) {
        return None;
    }
    let mut text = scenario_text(scenario, source);
    if on_feature {
        text.push_str(feature.description.as_deref().unwrap_or_default());
    }
    if on_rule {
        text.push_str(
            rule.and_then(|r| r.description.as_deref())
                .unwrap_or_default(),
        );
    }
    let cited: Vec<&str> = text
        .split(".issues/lute/")
        .skip(1)
        .filter_map(|rest| rest.split_once(".md").map(|(file, _)| file))
        .collect();
    let name = &scenario.name;
    if cited.is_empty() {
        return Some(format!("{name}: cites no .issues/lute/<file>.md"));
    }
    cited
        .into_iter()
        .find(|file| !exists(&format!("{file}.md")))
        .map(|file| format!("{name}: .issues/lute/{file}.md does not exist"))
}

/// The scenarios of the feature file `source` that [`lute_bug_problem`] refuses.
fn uncited_lute_bugs(source: &str, exists: &dyn Fn(&str) -> bool) -> Vec<String> {
    use cucumber::feature::Ext as _;
    let feature =
        cucumber::gherkin::Feature::parse(source, cucumber::gherkin::GherkinEnv::default())
            .expect("a feature that parses")
            .expand_examples()
            .expect("examples that expand");
    let in_rules = feature.rules.iter().flat_map(|rule| {
        rule.scenarios
            .iter()
            .map(move |scenario| (Some(rule), scenario))
    });
    feature
        .scenarios
        .iter()
        .map(|scenario| (None, scenario))
        .chain(in_rules)
        .filter_map(|(rule, scenario)| lute_bug_problem(&feature, rule, scenario, source, exists))
        .collect()
}

/// What the loaded scenarios broke, found by the filter of `run_the_suite`: every feature file Cucumber loads is
/// checked, in the full run and in a run of one crate's features alike (`--input`, `--child-run-only`).
static LUTE_BUG_PROBLEMS: Mutex<std::collections::BTreeSet<String>> =
    Mutex::new(std::collections::BTreeSet::new());

fn check_lute_bug_scenario(
    feature: &cucumber::gherkin::Feature,
    rule: Option<&cucumber::gherkin::Rule>,
    scenario: &Scenario,
) {
    let Some(source) = feature
        .path
        .as_ref()
        .and_then(|path| fs::read_to_string(path).ok())
    else {
        return;
    };
    let exists = |file: &str| {
        PathBuf::from(REPO)
            .join(".issues/lute")
            .join(file)
            .is_file()
    };
    if let Some(problem) = lute_bug_problem(feature, rule, scenario, &source, &exists) {
        let path = feature.path.as_ref().unwrap().display();
        LUTE_BUG_PROBLEMS
            .lock()
            .unwrap()
            .insert(format!("{path}: {problem}"));
    }
}

/// The lint is seen to catch what it must: no citation, a file that is not there, a tag on the Feature or on a Rule,
/// a tag set apart from its `Scenario:` by a blank line or a comment; and to accept a citation in a comment or in the
/// description of the Feature or Rule that carries the tag.
fn check_the_lute_bug_lint() {
    let real = |file: &str| file == "real.md";
    let sample = "Feature: f\n\n@lute-bug\nScenario: a\n  Given x\n\n@lute-bug\nScenario: b\n  See `.issues/lute/real.md`.\n\n\
                  @neoc-only\nScenario: c\n\n@lute-bug\n# `.issues/lute/gone.md`\nScenario: d\n\n\
                  @lute-bug\n\nScenario: e\n  Given x\n\n@lute-bug\n\n# `.issues/lute/real.md`\n\nScenario: f\n";
    assert_eq!(
        uncited_lute_bugs(sample, &real),
        [
            "a: cites no .issues/lute/<file>.md".to_string(),
            "d: .issues/lute/gone.md does not exist".to_string(),
            "e: cites no .issues/lute/<file>.md".to_string(),
        ],
        "the @lute-bug lint must catch a missing citation, a missing file, and a tag set apart from its scenario"
    );
    let next = "Feature: f\n\n@lute-bug\nScenario: g\n  Given x\n\n# `.issues/lute/real.md`\n@neoc-only\nScenario: h\n  Given y\n";
    assert_eq!(
        uncited_lute_bugs(next, &real),
        ["g: cites no .issues/lute/<file>.md".to_string()],
        "the next scenario's citation must not count for this one"
    );
    let outline = "Feature: f\n\nScenario Outline: o\n  Given <x>\n\n  @lute-bug\n  Examples:\n    | x |\n    | 1 |\n\n  \
                   # `.issues/lute/real.md`\n  Examples:\n    | x |\n    | 2 |\n";
    assert_eq!(
        uncited_lute_bugs(outline, &real),
        ["o: cites no .issues/lute/<file>.md".to_string()],
        "a sibling Examples block's citation must not count for the tagged block's rows"
    );
    let cited_outline = "Feature: f\n\nScenario Outline: o\n  Given <x>\n\n  # `.issues/lute/real.md`\n  @lute-bug\n  Examples:\n    | x |\n    | 1 |\n    | 2 |\n\n  \
                         Examples:\n    | x |\n    | 3 |\n";
    assert!(
        uncited_lute_bugs(cited_outline, &real).is_empty(),
        "a citation above the tagged block counts for its rows"
    );
    let on_feature = "@lute-bug\nFeature: f\n  A bug, `.issues/lute/real.md`.\n\nScenario: a\n\nScenario: b\n  Given x\n";
    assert!(
        uncited_lute_bugs(on_feature, &real).is_empty(),
        "a Feature's description cites for its scenarios"
    );
    let uncited_feature =
        "@lute-bug\nFeature: f\n\nScenario: a\n\nRule: r\n  Scenario: b\n    Given x\n";
    assert_eq!(
        uncited_lute_bugs(uncited_feature, &real),
        [
            "a: cites no .issues/lute/<file>.md".to_string(),
            "b: cites no .issues/lute/<file>.md".to_string(),
        ],
        "a @lute-bug on the Feature applies to every scenario, in a Rule too"
    );
    let on_rule = "Feature: f\n\nScenario: fine\n\n@lute-bug\nRule: r\n  A bug, `.issues/lute/gone.md`.\n\n  Scenario: a\n    Given x\n\n\
                   @lute-bug\nRule: s\n  Scenario: b\n    Given x\n";
    assert_eq!(
        uncited_lute_bugs(on_rule, &real),
        [
            "a: .issues/lute/gone.md does not exist".to_string(),
            "b: cites no .issues/lute/<file>.md".to_string(),
        ],
        "a @lute-bug on a Rule applies to its scenarios, and its description is where it cites"
    );
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some(CHILD_GUARDS) => return check_the_guards(),
        Some(CHILD_RUN) => return println!("{} scenarios ran", run_the_suite()),
        Some(CHILD_INPUT) => return probe_the_input(),
        _ => {}
    }
    check_the_lute_bug_lint();
    check_the_input();
    check_the_guards();
    check_the_process_probe();
    guards_ignore_the_environment();
    ambient_flags_do_not_suppress_the_run();
    println!("{} scenarios ran", run_the_suite());
}
