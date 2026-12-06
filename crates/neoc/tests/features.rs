//! Runs `features/*.feature`, the executable specification of the `neoc` command line, with cucumber-rs.
//!
//! Each scenario drives the built `neoc` binary as a user would: it runs it in a scratch folder with a home of its own
//! and a clean environment, and reads what it printed and how it ended. The scenarios never reach into the source.
//! `NEOC=/path/to/neoc cargo test -p neoc --test features` runs them against another binary. The run is strict: a
//! step with no definition, or a skipped one, fails it.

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
use std::process::{Command, Stdio};

use cucumber::gherkin::Step;
use cucumber::{World, given, then, when};
use tempfile::TempDir;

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
        let out = command.stdin(Stdio::null()).output().unwrap();
        self.run = Some(Run {
            status: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        });
    }

    fn last(&self) -> &Run {
        self.run
            .as_ref()
            .expect("a scenario runs a program before it looks at what it printed")
    }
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

#[then(regex = r"^the file `([^`]+)` does not exist$")]
fn file_missing(cli: &mut Cli, path: String) {
    assert!(!cli.work().join(&path).exists(), "{path} exists");
}

#[then(regex = r"^the file `([^`]+)` contains `(.*)`$")]
fn file_contains(cli: &mut Cli, path: String, text: String) {
    assert_eq!(fs::read_to_string(cli.work().join(path)).unwrap(), text);
}

fn main() {
    // `@unix` scenarios use what only Unix has (file names with a colon, `.so` paths, the compiled executable's name)
    let unix = cfg!(unix);
    futures::executor::block_on(Cli::cucumber().fail_on_skipped().filter_run_and_exit(
        concat!(env!("CARGO_MANIFEST_DIR"), "/features"),
        move |_, _, scenario| unix || !scenario.tags.iter().any(|tag| tag == "unix"),
    ));
}
