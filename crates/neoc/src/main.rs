// The binary exports the Luau C API from its dynamic symbol table for native modules (see build.rs), and Apple's
// linker warns about the unwind table that exporting makes large; it is not about this code.
#![allow(linker_messages)]

mod compile;
mod config;
mod dirs;
mod errors;
mod github;
mod host;
mod init;
mod install;
mod manifest;
mod module;
mod native;
mod ntar;
mod package;
mod permissions;
mod signals;
mod stdout;

use config::Config;
use errors::NeocError;
use host::{
    block_on_runtime_outcome, drain_scheduler, engine_with_args, fs_package_config,
    install_shutdown_handler, try_run_script,
};

use std::io::{BufReader, IsTerminal};
use std::path::Path;
use std::sync::Arc;

use neoc_vm::PackageConfig;
use std::{env, fs};

use clap::{Args, CommandFactory as _, Parser, Subcommand};
use permissions::{Context, LinePrompter, Permissions};
use std::ffi::OsString;

/// neoc — a Lua runtime with a curated standard library. Unsafe Lua globals are
/// stripped, and a script loads only the modules it is allowed (`neoc.json`,
/// `--allow`, or the prompt): zero trust, as Deno is. Allowing a module trusts
/// the script with everything that module can do; this is not an operating
/// system sandbox.
#[derive(Debug, Parser)]
#[command(name = "neoc", version, long_version = module::long_version(), about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Run a script (a `.luau` or `.lua` file, a folder or an archive), or an
    /// inline snippet with `--eval`, as `lute run` runs it. neoc's flags go
    /// before the script; every argument after it is the script's, flags and
    /// `--` included (`neoc run --allow @neoc/fs s.luau --verbose a`).
    #[command(
        override_usage = "neoc run [OPTIONS] <SCRIPT> [ARGS]...\n       neoc run [OPTIONS] --eval <SOURCE> [ARGS]..."
    )]
    Run(RunArgs),
    /// Start a project: an app, a Luau library, a native module in Rust, or an app with one. Writes files; never
    /// runs cargo.
    Init(init::Init),
    /// Make one executable of an app: neoc, the app's Luau, and the native libraries it needs, already built.
    Compile(compile::Compile),
    /// Build the app of a project into one sealed `.app.ntar` for each target: `dist/<name>-<version>-<target>.app.ntar`,
    /// which `neoc run` runs offline from any folder. Reads `loom.config.luau`; fetches nothing and never runs cargo.
    Build(ntar::Build),
    /// Install a published Luau or native package and add its project alias.
    Install(install::Install),
    /// Make one `.luau` file of a script and the Luau files it requires, which `neoc run` runs as it is.
    Bundle(package::Bundle),
    /// Share a package and publish versioned releases on GitHub.
    Github(github::Github),
    /// Native modules: the ABI this neoc loads, and whether a built library is one it loads.
    Module(module::Module),
}

/// `neoc run`'s command line, as clap reads it once [`separate_script_arguments`] has put a `--` after the script.
#[derive(Debug, Args)]
struct RunArgs {
    /// The script: a `.luau` or `.lua` file, or a package (a folder, a `.zip` or a `.tar.gz`).
    #[arg(required_unless_present = "eval", conflicts_with = "eval")]
    script: Option<String>,
    /// Evaluate the given Lua source string in-process instead of reading
    /// a file. It stands where the script would: what follows it is the
    /// snippet's arguments.
    #[arg(short = 'e', long = "eval", value_name = "SOURCE")]
    eval: Option<String>,
    #[command(flatten)]
    permissions: PermissionFlags,
    /// The script's arguments: every argument after the script (or after `--eval <SOURCE>`), as written, as `...`,
    /// `_NEOC_ARGS` and `@lute/process.args` give them.
    #[arg(last = true, value_name = "ARGS")]
    args: Vec<String>,
}

/// A subcommand's failure, as the plain line the others print.
fn ok_or_exit<T>(result: Result<T, String>) -> T {
    result.unwrap_or_else(|e| {
        eprintln!("error: {e}");
        neoc_vm::exit(1);
    })
}

/// Which modules a script may load. Anything else is asked about at a terminal
/// and refused elsewhere; `neoc.json` (found upward from the current
/// directory) lists what is always allowed.
#[derive(Debug, Args)]
struct PermissionFlags {
    /// Allow a module for this run (repeatable, or comma-separated), for
    /// example `--allow @neoc/http,@neoc/fs`. A native module is named bare:
    /// `--allow my_lib`. `NEOC_ALLOW` in the environment, written the same
    /// way, allows its modules too, and a process the script starts inherits
    /// it.
    #[arg(long = "allow", value_name = "MODULE", value_delimiter = ',')]
    allow: Vec<String>,
    /// Allow every module, without asking.
    #[arg(short = 'A', long = "allow-all")]
    allow_all: bool,
    /// Never ask: refuse a module that is not allowed, even at a terminal.
    #[arg(long = "no-prompt")]
    no_prompt: bool,
    /// The modules `NEOC_ALLOW` allows ([`ALLOW_VARIABLE`]), read by [`PermissionFlags::with_environment`].
    #[arg(skip)]
    environment: Vec<String>,
}

/// The environment variable that allows modules alongside `--allow`, with its syntax (decision 030).
const ALLOW_VARIABLE: &str = "NEOC_ALLOW";

/// The modules an `NEOC_ALLOW` value names: comma-separated as `--allow` takes them, with blanks around a name and empty
/// entries (an empty value, a trailing comma) ignored.
fn allow_list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

impl PermissionFlags {
    /// These flags with what `NEOC_ALLOW` allows added: the environment and the flags are combined, never one in place
    /// of the other.
    fn with_environment(mut self) -> Self {
        // unset (or not text) allows nothing, as an empty value does
        self.environment = allow_list(&env::var(ALLOW_VARIABLE).unwrap_or_default());
        self
    }

    /// Every module allowed by name: by `--allow`, then by `NEOC_ALLOW`.
    fn allowed(&self) -> impl Iterator<Item = &String> {
        self.allow.iter().chain(&self.environment)
    }
}

/// A namespaced module in `--allow` or `NEOC_ALLOW` that is not one of the runtime's is an error naming where it was
/// written.
fn check_flags(flags: &PermissionFlags) -> Result<(), Box<NeocError>> {
    check_known(&flags.allow, "--allow")?;
    check_known(&flags.environment, ALLOW_VARIABLE)
}

/// Wrap `s` in the ANSI green SGR codes used for passing test output.
fn green(s: &str) -> String {
    format!("\x1b[32m{s}\x1b[0m")
}

/// Wrap `s` in the ANSI red SGR codes used for failing test output.
fn red(s: &str) -> String {
    format!("\x1b[31m{s}\x1b[0m")
}

/// The refusal of a `.neoc` path, before anything runs. A `.neoc` file is the retired language's source: say so plainly
/// rather than feeding it to the Lua loader.
fn neoc_source_refused(path: &str) -> Option<String> {
    Path::new(path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("neoc"))
        .then(|| {
            format!(
                "error: {path}: `neoc run` runs Lua (`.lua`) scripts only; `.neoc` source is no longer supported"
            )
        })
}

/// Runs the script file `path` as `lute run` runs it: named as Lute names it (`./main.luau`), with `user_args` after
/// it. A test file (`*.test.lua`, `*.spec.lua`) ends with its verdict. `Err` is what stderr gets before the run ends
/// with status 1 ([`host::fail`]): the file could not be read or the script failed (empty when a test failed, which
/// the verdict said already).
async fn run(path: &str, user_args: &[String], config: &PackageConfig) -> Result<(), String> {
    if let Some(refused) = neoc_source_refused(path) {
        return Err(refused);
    }
    let source = fs::read_to_string(path).map_err(|e| format!("error: {path}: {e}"))?;
    let engine = engine_with_args(path, user_args, config);
    // named as Lute names the file it runs (`./main.luau`), in errors, `debug.info` and stack traces; a call site in it
    // is told the file it was read from, which the name may not be (`a\b.lua` is named `./a/b.lua`, as `a/b.lua` is)
    let name = neoc_vm::resolve::lute_path(path);
    neoc_vm::luau_require::note_script(&engine, path).map_err(|e| format!("error: {path}: {e}"))?;
    let files = |chunk: &str| fs::read_to_string(chunk).ok();
    try_run_script(&engine, source.as_bytes(), &name, &files).await?;
    drain_scheduler(&engine).await;
    if !(path.ends_with(".test.lua") || path.ends_with(".spec.lua")) {
        return Ok(());
    }
    let (passed, failed) = neoc_vm::modules::lib::test::summary(&engine);
    println!();
    if failed == 0 {
        println!("{}", green(&format!("{passed} passed")));
        Ok(())
    } else {
        println!("{}", red(&format!("{passed} passed, {failed} failed")));
        Err(String::new())
    }
}

/// Evaluates an inline Lua snippet in-process, with no file on disk, under the chunk name `<eval>`. The arguments after
/// the source are bound as `_NEOC_ARGS`. `Err` is what stderr gets when it fails.
async fn run_eval(
    source: &str,
    user_args: &[String],
    config: &PackageConfig,
) -> Result<(), String> {
    let engine = engine_with_args("<eval>", user_args, config);
    try_run_script(&engine, source.as_bytes(), "<eval>", &|_| None).await?;
    drain_scheduler(&engine).await;
    Ok(())
}

/// `neoc run`: a package (a folder, a `.zip` or a `.tar.gz`) with its own entry, files and permissions; else a script
/// file or `--eval`, under `neoc.json`, the flags and `NEOC_ALLOW`. `Err` is what stderr gets before the run ends with
/// status 1.
fn run_command(run_args: RunArgs) -> Result<(), String> {
    let RunArgs {
        script,
        eval,
        permissions,
        args,
    } = run_args;
    let permissions = permissions.with_environment();
    if let Some(path) = script.as_deref().filter(|path| ntar::is_ntar_path(path)) {
        ntar::run(path, args, &permissions);
        return Ok(());
    }
    if let Some(path) = script
        .as_deref()
        .filter(|path| package::is_package_path(path))
    {
        package::run(path, args, &permissions);
        return Ok(());
    }
    let config = build_package_config(&permissions, eval.as_deref())
        .map_err(|e| format!("{:?}", miette::Report::new(*e)))?;
    install_shutdown_handler();
    block_on_runtime_outcome(trace_mode(eval.as_deref()), async move {
        match (eval, script) {
            (Some(source), _) => run_eval(&source, &args, &config).await,
            (None, path) => run(&path.unwrap_or_default(), &args, &config).await,
        }
    })
}

/// The execution mode a run of `neoc run` records in its trace (`NEOC_TRACE_ENDPOINT`): `eval` for an inline snippet,
/// `file` for a script file. (A package and a compiled executable record `package` and `compiled`.)
fn trace_mode(eval: Option<&str>) -> &'static str {
    if eval.is_some() { "eval" } else { "file" }
}

/// A built-in module name (scoped: `@neoc/fs`, `@lute/process`) that is not one of the runtime's is an error that lists
/// the close ones, and so is a former built-in name (`std:fs`), which says the new one. A bare name is a native
/// module, which is looked for only when it is required.
fn check_known(modules: &[String], origin: &str) -> Result<(), Box<NeocError>> {
    let lute: Vec<String> = neoc_vm::lute::names()
        .into_iter()
        .map(neoc_vm::lute::grant_name)
        .collect();
    let mut known: Vec<&str> = lute.iter().map(String::as_str).collect();
    for name in neoc_vm::modules::names() {
        known.push(name);
    }
    let namespaced = modules
        .iter()
        .filter(|name| neoc_vm::modules::is_scoped(name) || name.contains(':'));
    match namespaced
        .into_iter()
        .find(|name| !known.contains(&name.as_str()))
    {
        Some(name) => Err(Box::new(errors::unknown_allowed(name, origin, &known))),
        None => Ok(()),
    }
}

/// What `package` and `require` are made of for this run: `neoc.json`, `--allow` and `NEOC_ALLOW` grant modules, `-A` grants
/// them all, and a person at a terminal is asked about the rest.
fn build_package_config(
    flags: &PermissionFlags,
    eval_source: Option<&str>,
) -> Result<PackageConfig, Box<NeocError>> {
    let dir = env::current_dir().map_err(|e| {
        Box::new(NeocError::Runtime(format!(
            "cannot read the working directory: {e}"
        )))
    })?;
    let config = Config::discover(&dir).map_err(|e| Box::new(NeocError::Config(e.to_string())))?;
    if let Some(config) = &config {
        check_known(&config.allow, &config.path.display().to_string())?;
    }
    check_flags(flags)?;

    let allow: Vec<String> = config
        .iter()
        .flat_map(|c| c.allow.clone())
        .chain(flags.allowed().cloned())
        .collect();
    let mut policy = policy_for(flags, allow, dir, config.map(|c| c.path));
    if let Some(source) = eval_source {
        policy = policy.with_eval_source(source);
    }
    Ok(fs_package_config(Some(Arc::new(policy))))
}

/// The policy of a run: `allow` and `-A` grant modules, and a person at a terminal is asked about the rest ("allow
/// always" writes `config`, or a new `neoc.json` in `dir` when there is none).
fn policy_for(
    flags: &PermissionFlags,
    allow: impl IntoIterator<Item = String>,
    dir: std::path::PathBuf,
    config: Option<std::path::PathBuf>,
) -> Permissions {
    let mut policy =
        Permissions::new(allow, flags.allow_all, Context::Run, dir).with_config(config);
    if let Some(prompter) = terminal_prompter(flags) {
        policy = policy.with_prompter(Box::new(prompter));
    }
    policy
}

/// Whoever is at the terminal, if anyone is: stdin and stderr are both a terminal and `--no-prompt` was not given.
fn terminal_prompter(
    flags: &PermissionFlags,
) -> Option<LinePrompter<BufReader<std::io::Stdin>, std::io::Stderr>> {
    let interactive =
        !flags.no_prompt && std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    // one byte at a time: stdin's own buffer is shared, so what the script reads next is not swallowed
    interactive.then(|| {
        LinePrompter::new(
            BufReader::with_capacity(1, std::io::stdin()),
            std::io::stderr(),
        )
    })
}

/// Whether a first argument that is not a subcommand names a script: an existing file, or a name ending in `.luau` or
/// `.lua`, in any case (so a missing script is reported as missing). Any other word stays clap's unknown subcommand,
/// exit 2 (story 024). The name's end is matched as it is written, so `.luau` alone is a script's name too (where
/// `Path::extension` sees a file named `.luau` with no extension).
fn names_a_script(first: &str) -> bool {
    let ends_with = |suffix: &str| {
        first
            .len()
            .checked_sub(suffix.len())
            .and_then(|at| first.as_bytes().get(at..))
            .is_some_and(|end| end.eq_ignore_ascii_case(suffix.as_bytes()))
    };
    ends_with(".luau") || ends_with(".lua") || std::path::Path::new(first).is_file()
}

/// The command line as clap reads it. A first argument that is no subcommand or flag and names a script
/// ([`names_a_script`]) is run, as Lute's CLI takes it (`climain.cpp`, "Default to 'run' command"): `neoc s.luau a b` is
/// `neoc run s.luau a b`, every argument after the script being the script's own ([`separate_script_arguments`]).
fn command_line(args: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    let mut args: Vec<OsString> = args.into_iter().collect();
    let command = Cli::command();
    let known = |name: &str| {
        name == "help"
            || command.get_subcommands().any(|sub| {
                sub.get_name() == name || sub.get_all_aliases().any(|alias| alias == name)
            })
    };
    let script = args.get(1).is_some_and(|first| {
        let first = first.to_string_lossy();
        !first.starts_with('-') && !known(&first) && names_a_script(&first)
    });
    if script {
        let rest = args.split_off(2);
        args.insert(1, OsString::from("run"));
        args.push(OsString::from("--"));
        args.extend(rest);
        return args;
    }
    if args.get(1).is_some_and(|first| first == "run") {
        separate_script_arguments(&mut args);
    }
    args
}

/// What an argument of `neoc run` before the script is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RunArg {
    /// One of neoc's flags (clap checks which), with its value in the same argument if it takes one.
    Flag,
    /// `--allow`, whose value is the next argument.
    AllowThenValue,
    /// `-e`/`--eval` with its source joined (`--eval=print(1)`, `-eprint(1)`): it stands where the script would.
    Eval,
    /// `-e`/`--eval`, whose source is the next argument: the two stand where the script would.
    EvalThenSource,
    /// Not a flag: the script.
    Script,
}

/// What `arg`, before the script of `neoc run`, is: a flag is anything that starts with `-` (a short flag may be joined
/// with others, `-Ae`, and `-e` with its source, `-eprint(1)`), except `-` alone.
fn run_arg(arg: &str) -> RunArg {
    match arg {
        "--allow" => RunArg::AllowThenValue,
        "--eval" => RunArg::EvalThenSource,
        long if long.starts_with("--eval=") => RunArg::Eval,
        long if long.starts_with("--") => RunArg::Flag,
        short if short.len() > 1 && short.starts_with('-') => match short.find('e') {
            Some(at) if at + 1 == short.len() => RunArg::EvalThenSource,
            Some(_) => RunArg::Eval,
            None => RunArg::Flag,
        },
        _ => RunArg::Script,
    }
}

/// `neoc run`'s command line as `lute run` takes it (decision 037): neoc's flags come first, then the script (or
/// `--eval <source>`, which stands where the script would), and every argument after it is the script's, as it was
/// written, flags, further paths and `--` included (Lute's `handleRunCommand` hands the script everything after its
/// path). A `--` is put right after the script, so clap reads the rest as the script's arguments. A `--` before the
/// script is left to clap.
fn separate_script_arguments(args: &mut Vec<OsString>) {
    let mut index = 2;
    while let Some(arg) = args.get(index) {
        let arg = arg.to_string_lossy();
        if arg == "--" {
            return;
        }
        let after = match run_arg(&arg) {
            RunArg::Flag => {
                index += 1;
                continue;
            }
            RunArg::AllowThenValue => {
                index += 2;
                continue;
            }
            RunArg::Eval | RunArg::Script => index + 1,
            RunArg::EvalThenSource => index + 2,
        };
        if after < args.len() {
            args.insert(after, OsString::from("--"));
        }
        return;
    }
}

// coverage: the process's entry point, which unit tests cannot call (it reads the process's own arguments and ends the
// process); the features run it, and unit tests cover what it calls (`command_line`, `run_command`)
fn main() {
    stdout::write_each_line_at_once();

    // A self-contained executable carries its payload in a trailer and is invoked as `<exe> [script args]`, with no
    // subcommand: run it before clap parses, so bundled binaries never see a CLI surface.
    if host::run_if_embedded() {
        return;
    }

    match Cli::parse_from(command_line(env::args_os())).command {
        Commands::Github(args) => ok_or_exit(github::run(args)),
        Commands::Init(args) => ok_or_exit(init::run(&args)),
        Commands::Compile(args) => {
            // coverage: the process's entry point; unit tests check every report a failure gives (`Failure::report`)
            // and `tests/package.rs` checks the command
            let output =
                compile::run(&args).unwrap_or_else(|failure| host::fail(&failure.report()));
            println!("built {}", output.display());
        }
        Commands::Install(args) => println!("installed {}", ok_or_exit(install::run(&args))),
        Commands::Build(args) => {
            for built in ok_or_exit(ntar::build(&args)) {
                println!("built {} (sha256 {})", built.file.display(), built.digest);
            }
        }
        Commands::Bundle(args) => {
            let output = ok_or_exit(package::bundle(&args));
            println!("built {}", output.display());
        }
        Commands::Module(args) => println!("{}", ok_or_exit(module::run(&args))),
        // coverage: the process's entry point (clap reads the process's own arguments); what `run_command` reports, which
        // unit tests check, ends the process here, and the features check it
        Commands::Run(run_args) => {
            run_command(run_args).unwrap_or_else(|report| host::fail(&report));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(args: &[&str]) -> Vec<String> {
        command_line(args.iter().map(OsString::from))
            .into_iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    /// The trace of a run records how it ran: `eval` for an inline snippet, `file` for a script file (not `run`).
    #[test]
    fn a_run_records_file_or_eval_as_its_trace_mode() {
        assert_eq!(trace_mode(Some("print(1)")), "eval");
        assert_eq!(trace_mode(Some("")), "eval");
        assert_eq!(trace_mode(None), "file");
    }

    #[test]
    fn a_first_argument_that_is_no_subcommand_or_flag_is_a_script_to_run() {
        assert_eq!(
            line(&["neoc", "s.luau", "a", "-A", "--"]),
            ["neoc", "run", "s.luau", "--", "a", "-A", "--"]
        );
        assert_eq!(line(&["neoc", "s.luau"]), ["neoc", "run", "s.luau", "--"]);
        assert_eq!(line(&["neoc", "s.lua"]), ["neoc", "run", "s.lua", "--"]);
        // an existing file runs whatever its name (the tests run in the crate's folder)
        assert_eq!(
            line(&["neoc", "Cargo.toml", "a"]),
            ["neoc", "run", "Cargo.toml", "--", "a"]
        );
        for kept in [
            &["neoc", "run", "s.luau"][..],
            &["neoc", "help"],
            &["neoc", "bundle", "x"],
            &["neoc", "-A", "s.luau"],
            &["neoc", "--version"],
            &["neoc"],
            &["neoc", "bogus"],
            &["neoc", "build", "x"],
        ] {
            assert_eq!(line(kept), kept, "{kept:?}");
        }
    }

    /// Decision 037: neoc's flags come before the script, and every argument after it (or after `--eval <source>`) is
    /// the script's, as written: clap is handed a `--` right after the script.
    #[test]
    fn every_argument_after_the_script_of_run_is_the_scripts() {
        let cases: &[(&[&str], &[&str])] = &[
            (
                &[
                    "neoc", "run", "s.luau", "--allow", "x", "-A", "--", "b.luau", "-h",
                ],
                &[
                    "neoc", "run", "s.luau", "--", "--allow", "x", "-A", "--", "b.luau", "-h",
                ],
            ),
            (
                &[
                    "neoc",
                    "run",
                    "--allow",
                    "@neoc/fs",
                    "-A",
                    "--no-prompt",
                    "--allow=x",
                    "s.luau",
                    "a",
                ],
                &[
                    "neoc",
                    "run",
                    "--allow",
                    "@neoc/fs",
                    "-A",
                    "--no-prompt",
                    "--allow=x",
                    "s.luau",
                    "--",
                    "a",
                ],
            ),
            (
                &["neoc", "run", "-e", "print(1)", "a", "--"],
                &["neoc", "run", "-e", "print(1)", "--", "a", "--"],
            ),
            (
                &["neoc", "run", "--eval", "print(1)", "s.luau"],
                &["neoc", "run", "--eval", "print(1)", "--", "s.luau"],
            ),
            (
                &["neoc", "run", "--eval=print(1)", "-A"],
                &["neoc", "run", "--eval=print(1)", "--", "-A"],
            ),
            (
                &["neoc", "run", "-Ae", "print(1)", "a"],
                &["neoc", "run", "-Ae", "print(1)", "--", "a"],
            ),
            (
                &["neoc", "run", "-eprint(1)", "a"],
                &["neoc", "run", "-eprint(1)", "--", "a"],
            ),
            (&["neoc", "run", "-", "a"], &["neoc", "run", "-", "--", "a"]),
        ];
        for (given, read) in cases {
            assert_eq!(line(given), *read, "{given:?}");
        }
        for kept in [
            &["neoc", "run", "s.luau"][..],
            &["neoc", "run", "-A", "--no-prompt", "s.luau"],
            &["neoc", "run", "-e", "print(1)"],
            &["neoc", "run", "--allow"],
            &["neoc", "run", "-h"],
            &["neoc", "run", "--", "s.luau", "a"],
            &["neoc", "run"],
        ] {
            assert_eq!(line(kept), kept, "{kept:?}");
        }
    }

    /// What clap makes of the command line: the script, the snippet and their arguments, flags and `--` included.
    #[test]
    fn clap_reads_the_script_and_its_arguments() {
        let parsed = |args: &[&str]| match Cli::try_parse_from(line(args)).map(|cli| cli.command) {
            Ok(Commands::Run(RunArgs {
                script,
                eval,
                permissions,
                args,
            })) => Some((script, eval, permissions.allow, args)),
            _ => None,
        };
        let owned = |words: &[&str]| {
            words
                .iter()
                .map(|word| (*word).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            parsed(&[
                "neoc", "run", "--allow", "@neoc/fs", "s.luau", "--allow", "x", "--", "a"
            ]),
            Some((
                Some("s.luau".to_owned()),
                None,
                owned(&["@neoc/fs"]),
                owned(&["--allow", "x", "--", "a"])
            ))
        );
        assert_eq!(
            parsed(&["neoc", "run", "-e", "print(1)", "s.luau", "-e", "x"]),
            Some((
                None,
                Some("print(1)".to_owned()),
                vec![],
                owned(&["s.luau", "-e", "x"])
            ))
        );
        assert_eq!(
            parsed(&["neoc", "s.luau", "-A"]),
            Some((Some("s.luau".to_owned()), None, vec![], owned(&["-A"])))
        );
        // a script is required, and an unknown flag before it is clap's mistake
        assert_eq!(parsed(&["neoc", "run", "--", "s.luau"]), None);
        assert_eq!(parsed(&["neoc", "run", "--bogus", "s.luau"]), None);
    }

    /// The `.neoc` refusal names the retired language.
    #[test]
    fn a_neoc_source_is_refused() {
        assert!(
            neoc_source_refused("old.NEOC")
                .is_some_and(|said| said.contains("no longer supported"))
        );
        assert_eq!(neoc_source_refused("new.luau"), None);
    }

    /// `run` of a file: what it prints, and what stderr gets when it fails, as `lute run` names the script.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_file_runs_as_lute_runs_it_and_a_failure_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
        let config = fs_package_config(None);
        fs::write(
            path("ok.luau"),
            "assert(select('#', ...) == 2 and select(2, ...) == 'a')",
        )
        .unwrap();
        assert_eq!(
            run(&path("ok.luau"), &["a".to_owned()], &config).await,
            Ok(())
        );
        fs::write(
            path("fails.luau"),
            "local x = nil\nerror('boom ' .. tostring(x))",
        )
        .unwrap();
        let failed = run(&path("fails.luau"), &[], &config).await.unwrap_err();
        // named as Lute names it: with `/` for every separator, a Windows path's too
        assert!(
            failed.starts_with(&format!(
                "{}:2: boom nil\nstacktrace:\n",
                path("fails.luau").replace('\\', "/")
            )),
            "{failed}"
        );
        let missing = run(&path("missing.luau"), &[], &config).await.unwrap_err();
        assert!(
            missing.starts_with(&format!("error: {}: ", path("missing.luau"))),
            "{missing}"
        );
        // a require that fails in another file of the script reads that file for its diagnostic
        fs::write(path("uses.luau"), "require('./inner')").unwrap();
        fs::write(path("inner.luau"), "local x = 1\nrequire('nothere')").unwrap();
        let inner = run(&path("uses.luau"), &[], &config).await.unwrap_err();
        assert!(inner.contains("require('nothere')"), "{inner}");
        let retired = run(&path("old.neoc"), &[], &config).await.unwrap_err();
        assert!(retired.contains("no longer supported"), "{retired}");
    }

    /// Story 002: a `require` the person is asked about shows its line from the file its code was read from, the
    /// script run or a module it requires, though both are named `.../a/b.lua` where `\` is no separator: the script
    /// is `a\b.lua`, the module `a/b.lua`.
    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_prompt_shows_the_line_from_the_file_the_require_is_in() {
        use std::sync::Mutex;
        struct Shown(Arc<Mutex<Vec<Option<String>>>>);
        impl permissions::Prompter for Shown {
            fn ask(&mut self, request: &permissions::Request<'_>) -> permissions::Answer {
                let line = request
                    .line_text
                    .map(|line| format!("{}: {line}", request.module));
                self.0.lock().unwrap().push(line);
                permissions::Answer::Once
            }
        }
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("a")).unwrap();
        let script = dir.path().join("a\\b.lua").to_string_lossy().into_owned();
        fs::write(
            &script,
            "local x = 1\nlocal json = require('@neoc/json')\nreturn require('./b')",
        )
        .unwrap();
        fs::write(
            dir.path().join("a/b.lua"),
            "-- the module\nlocal http = require('@neoc/http')\nreturn http",
        )
        .unwrap();
        let shown = Arc::new(Mutex::new(Vec::new()));
        let policy = Permissions::new([], false, Context::Run, dir.path().to_path_buf())
            .with_prompter(Box::new(Shown(shown.clone())));
        let config = fs_package_config(Some(Arc::new(policy)));
        assert_eq!(run(&script, &[], &config).await, Ok(()));
        assert_eq!(
            *shown.lock().unwrap(),
            [
                Some("@neoc/json: local json = require('@neoc/json')".to_owned()),
                Some("@neoc/http: local http = require('@neoc/http')".to_owned())
            ]
        );
    }

    /// `neoc run` once clap has read it: a package, a script file or `--eval`, and what stderr gets when it fails.
    #[test]
    fn neoc_run_runs_a_package_a_file_or_a_snippet() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
        let read = |words: &[&str]| match Cli::try_parse_from(line(words)).map(|cli| cli.command) {
            Ok(Commands::Run(run_args)) => run_args,
            other => panic!("not a run: {other:?}"),
        };
        fs::create_dir_all(path("app")).unwrap();
        fs::write(path("app/main.luau"), "assert(select('#', ...) == 2)").unwrap();
        assert_eq!(
            run_command(read(&["neoc", "run", "--no-prompt", &path("app"), "a"])),
            Ok(())
        );
        fs::write(path("s.luau"), "assert(select(2, ...) == 'x')").unwrap();
        assert_eq!(
            run_command(read(&["neoc", "run", "--no-prompt", &path("s.luau"), "x"])),
            Ok(())
        );
        let failed = run_command(read(&["neoc", "run", &path("s.luau"), "y"])).unwrap_err();
        assert!(failed.contains("assertion failed!"), "{failed}");
        assert_eq!(
            run_command(read(&["neoc", "run", "-e", "assert(... == '<eval>')"])),
            Ok(())
        );
        let raised = run_command(read(&["neoc", "run", "-e", "error('no', 0)"])).unwrap_err();
        assert!(raised.starts_with("no\nstacktrace:"), "{raised}");
        let unknown = run_command(read(&[
            "neoc",
            "run",
            "--allow",
            "@neoc/jsn",
            &path("s.luau"),
        ]))
        .unwrap_err();
        assert!(
            unknown.contains("@neoc/jsn") && unknown.contains("@neoc/json"),
            "{unknown}"
        );
    }

    /// A test file ends with its verdict: a failed test fails the run, with nothing more for stderr.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_test_file_ends_with_its_verdict() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
        let config = fs_package_config(None);
        let test = |body: &str| {
            format!("local t = require('@neoc/test')\nt.test('one', function() {body} end)\n")
        };
        fs::write(path("good.test.lua"), test("t.expect(1):toBe(1)")).unwrap();
        assert_eq!(run(&path("good.test.lua"), &[], &config).await, Ok(()));
        fs::write(path("bad.spec.lua"), test("t.expect(1):toBe(2)")).unwrap();
        assert_eq!(
            run(&path("bad.spec.lua"), &[], &config).await,
            Err(String::new())
        );
    }

    #[test]
    fn neoc_allow_is_split_as_allow_is_and_blanks_are_ignored() {
        assert_eq!(
            allow_list("@neoc/http,@neoc/fs"),
            ["@neoc/http", "@neoc/fs"]
        );
        assert_eq!(
            allow_list(" @lute/io , ,@lute/fs,"),
            ["@lute/io", "@lute/fs"]
        );
        assert!(allow_list("").is_empty());
    }
}
