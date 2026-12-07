// The binary exports the Luau C API from its dynamic symbol table for native modules (see build.rs), and Apple's
// linker warns about the unwind table that exporting makes large; it is not about this code.
#![allow(linker_messages)]

mod compile;
mod config;
mod dirs;
mod errors;
mod host;
mod init;
mod module;
mod native;
mod package;
mod permissions;

use config::Config;
use errors::NeocError;
use host::{
    block_on_runtime, drain_scheduler, engine_with_args, fs_package_config,
    install_shutdown_handler, report_error, run_script,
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
    /// Run one or more Lua scripts (globs expand internally), or evaluate an
    /// inline snippet with `--eval`. Pass script arguments after `--`; after
    /// the script, a flag that is not neoc's begins them, as `lute run` takes it
    /// (`neoc run s.luau --verbose a`).
    Run {
        /// Script files or globs (for example `tests/**/*.test.lua`).
        #[arg(required_unless_present = "eval", conflicts_with = "eval")]
        paths: Vec<String>,
        /// Evaluate the given Lua source string in-process instead of reading
        /// files.
        #[arg(short = 'e', long = "eval", value_name = "SOURCE")]
        eval: Option<String>,
        #[command(flatten)]
        permissions: PermissionFlags,
        /// The script's arguments (after `--`, or from the first flag after the script that is not neoc's), as
        /// `...`, `_NEOC_ARGS` and `@lute/process.args` give them.
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Start a project: an app, a Luau library, a native module in Rust, or an app with one. Writes files; never
    /// runs cargo.
    Init(init::Init),
    /// Make one executable of an app: neoc, the app's Luau, and the native libraries it needs, already built.
    Compile(compile::Compile),
    /// Make one `.luau` file of a script and the Luau files it requires, which `neoc run` runs as it is.
    Bundle(package::Bundle),
    /// Native modules: the ABI this neoc loads, and whether a built library is one it loads.
    Module(module::Module),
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
    /// example `--allow lib:http,std:fs`. A native module is named bare:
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

/// Expand one glob pattern to the matching file paths, walking from its leading
/// literal prefix so unrelated trees aren't scanned. Returns an error string
/// (bad pattern, walk failure, or no matches) rather than exiting — the caller
/// owns the exit policy.
fn glob_expand(pattern: &str) -> Result<Vec<String>, String> {
    let invalid = |e: globset::Error| format!("invalid pattern {pattern}: {e}");
    // a `*` stays within one folder: only `**` goes through them
    let glob = globset::GlobBuilder::new(pattern)
        .literal_separator(true)
        .build()
        .map_err(invalid)?;
    // a set, not `Glob::compile_matcher`: that panics on a pattern whose regex is too big (deeply nested braces),
    // where the set's `build` returns the error
    let matcher = globset::GlobSetBuilder::new()
        .add(glob)
        .build()
        .map_err(invalid)?;

    let base = Path::new(pattern)
        .ancestors()
        .find(|p| !p.to_string_lossy().contains(['*', '?', '[']))
        .filter(|&p| p != Path::new(""))
        .unwrap_or(Path::new("."));

    let mut paths = Vec::new();
    for entry in walkdir::WalkDir::new(base).sort_by_file_name() {
        let entry = entry.map_err(|e| e.to_string())?;
        // a pattern without a leading `./` names paths without one, which the walk from `.` has
        let named = if pattern.starts_with("./") {
            entry.path()
        } else {
            entry.path().strip_prefix(".").unwrap_or(entry.path())
        };
        if entry.file_type().is_file() && matcher.is_match(named) {
            paths.push(entry.path().to_string_lossy().into_owned());
        }
    }
    if paths.is_empty() {
        return Err(format!("no matches for pattern: {pattern}"));
    }
    Ok(paths)
}

fn expand_args(args: impl Iterator<Item = String>) -> Vec<String> {
    let mut paths = Vec::new();
    for arg in args {
        if arg.contains('*') || arg.contains('?') || arg.contains('[') {
            match glob_expand(&arg) {
                Ok(matched) => paths.extend(matched),
                Err(e) => {
                    eprintln!("error: {e}");
                    neoc_vm::exit(1);
                }
            }
        } else {
            paths.push(arg);
        }
    }
    paths
}

/// Wrap `s` in the ANSI green SGR codes used for passing test output.
fn green(s: &str) -> String {
    format!("\x1b[32m{s}\x1b[0m")
}

/// Wrap `s` in the ANSI red SGR codes used for failing test output.
fn red(s: &str) -> String {
    format!("\x1b[31m{s}\x1b[0m")
}

/// Refuses `.neoc` paths before anything runs. A `.neoc` file is the retired
/// language's source: say so plainly rather than feeding it to the Lua loader,
/// and do it up front so `neoc run a.lua old.neoc` runs nothing.
fn reject_neoc_paths(paths: &[String]) {
    for path in paths {
        if Path::new(path)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("neoc"))
        {
            eprintln!(
                "error: {path}: `neoc run` runs Lua (`.lua`) scripts only; \
                 `.neoc` source is no longer supported"
            );
            neoc_vm::exit(1);
        }
    }
}

async fn run(paths: &[String], user_args: &[String], config: &PackageConfig) {
    reject_neoc_paths(paths);
    install_shutdown_handler();

    let mut total_passed = 0u32;
    let mut total_failed = 0u32;
    let multi = paths.len() > 1;

    for path in paths {
        let source = fs::read_to_string(path).unwrap_or_else(|e| {
            eprintln!("error: {path}: {e}");
            neoc_vm::exit(1);
        });

        let engine = engine_with_args(path, user_args, config);
        // named as Lute names the file it runs (`./main.luau`), in errors, `debug.info` and stack traces
        let name = neoc_vm::resolve::lute_path(path);
        run_script(&engine, source.as_bytes(), &name, &|chunk| {
            fs::read_to_string(chunk).ok()
        })
        .await;
        drain_scheduler(&engine).await;

        let is_test = path.ends_with(".test.lua") || path.ends_with(".spec.lua");
        if is_test {
            let (passed, failed) = neoc_vm::modules::lib::test::summary(&engine);
            total_passed += passed;
            total_failed += failed;
            if multi {
                if failed == 0 {
                    println!("{} {path} ({passed} passed)", green("✓"));
                } else {
                    println!("{} {path} ({passed} passed, {failed} failed)", red("✗"));
                }
            } else {
                println!();
                if failed == 0 {
                    println!("{}", green(&format!("{passed} passed")));
                } else {
                    println!("{}", red(&format!("{passed} passed, {failed} failed")));
                }
            }
        }
    }

    if multi && (total_passed > 0 || total_failed > 0) {
        println!();
        if total_failed == 0 {
            println!("{}", green(&format!("{total_passed} passed")));
        } else {
            println!(
                "{}",
                red(&format!("{total_passed} passed, {total_failed} failed"))
            );
            neoc_vm::exit(1);
        }
    } else if total_failed > 0 {
        neoc_vm::exit(1);
    }
}

/// Evaluates an inline Lua snippet in-process, with no file on disk, under the
/// chunk name `<eval>`. Script arguments after `--` are bound as `_NEOC_ARGS`.
async fn run_eval(source: &str, user_args: &[String], config: &PackageConfig) {
    install_shutdown_handler();

    let engine = engine_with_args("<eval>", user_args, config);
    run_script(&engine, source.as_bytes(), "<eval>", &|_| None).await;
    drain_scheduler(&engine).await;
}

/// A namespaced module name that is not one of the runtime's is an error that lists the close ones. A bare name is a
/// native module, which is looked for only when it is required.
fn check_known(modules: &[String], origin: &str) -> Result<(), Box<NeocError>> {
    let known: Vec<&str> = neoc_vm::modules::names().collect();
    let namespaced = modules.iter().filter(|name| name.contains(':'));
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
/// `neoc run s.luau -- a b`, every argument after the script being the script's own.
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

/// `neoc run`'s own flags that take a value, written as the next argument (`--allow std:fs`) unless joined with `=`.
const RUN_VALUE_FLAGS: &[&str] = &["--allow", "-e", "--eval"];

/// `neoc run`'s own flags that take none.
const RUN_FLAGS: &[&str] = &["-A", "--allow-all", "--no-prompt", "-h", "--help"];

/// Whether `arg` is one of `neoc run`'s own flags, and whether its value is the next argument.
fn run_flag(arg: &str) -> Option<bool> {
    if RUN_VALUE_FLAGS.contains(&arg) {
        return Some(true);
    }
    let joined = RUN_VALUE_FLAGS.iter().any(|flag| {
        arg.strip_prefix(flag)
            .is_some_and(|rest| rest.starts_with('='))
    });
    (joined || RUN_FLAGS.contains(&arg)).then_some(false)
}

/// `neoc run <script> --flag a b`, as `lute run` takes it: once the script is named, the first argument that is not one
/// of neoc's own flags and starts with `-` begins the script's arguments, and it and everything after it are the
/// script's (Lute's `handleRunCommand` hands the script every argument after its path). A `--` is put before it, so
/// clap reads the rest as the script's arguments. neoc's own flags (`--allow`, `-A`, `--no-prompt`) and further
/// script paths before it keep their meaning (decided for neoc: see story 030's known differences), and a `--`
/// already written is left as it is.
fn separate_script_arguments(args: &mut Vec<OsString>) {
    let mut index = 2;
    let mut script = false;
    while let Some(arg) = args.get(index) {
        let arg = arg.to_string_lossy();
        if arg == "--" {
            return;
        }
        match run_flag(&arg) {
            Some(true) => index += 2,
            Some(false) => index += 1,
            None if arg.starts_with('-') => {
                if script {
                    args.insert(index, OsString::from("--"));
                }
                return;
            }
            None => {
                script = true;
                index += 1;
            }
        }
    }
}

fn main() {
    // A self-contained executable carries its payload in a trailer and is invoked as `<exe> [script args]`, with no
    // subcommand: run it before clap parses, so bundled binaries never see a CLI surface.
    if host::run_if_embedded() {
        return;
    }

    match Cli::parse_from(command_line(env::args_os())).command {
        Commands::Init(args) => ok_or_exit(init::run(&args)),
        Commands::Compile(args) => {
            let output = ok_or_exit(compile::run(&args));
            println!("built {}", output.display());
        }
        Commands::Bundle(args) => {
            let output = ok_or_exit(package::bundle(&args));
            println!("built {}", output.display());
        }
        Commands::Module(args) => println!("{}", ok_or_exit(module::run(&args))),
        Commands::Run {
            paths,
            eval,
            permissions,
            args,
        } => {
            let permissions = permissions.with_environment();
            // a directory, a .zip or a .tar.gz is a package: its own entry, files and permissions
            if let ([path], None) = (paths.as_slice(), &eval)
                && package::is_package_path(path)
            {
                package::run(path, args, &permissions);
                return;
            }
            let config = build_package_config(&permissions, eval.as_deref())
                .unwrap_or_else(|e| report_error(*e));
            if let Some(source) = eval {
                block_on_runtime(
                    "eval",
                    async move { run_eval(&source, &args, &config).await },
                );
            } else {
                let resolved = expand_args(paths.into_iter());
                if resolved.is_empty() {
                    eprintln!("error: no scripts to run");
                    neoc_vm::exit(1);
                }
                block_on_runtime("file", async move { run(&resolved, &args, &config).await });
            }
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

    #[test]
    fn a_first_argument_that_is_no_subcommand_or_flag_is_a_script_to_run() {
        assert_eq!(
            line(&["neoc", "s.luau", "a", "-A"]),
            ["neoc", "run", "s.luau", "--", "a", "-A"]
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

    #[test]
    fn an_unknown_flag_after_the_script_of_run_begins_the_scripts_arguments() {
        assert_eq!(
            line(&["neoc", "run", "s.luau", "--flag", "a", "-A"]),
            ["neoc", "run", "s.luau", "--", "--flag", "a", "-A"]
        );
        assert_eq!(
            line(&[
                "neoc",
                "run",
                "--allow",
                "std:fs",
                "s.luau",
                "-A",
                "--allow=x",
                "b.luau",
                "-v"
            ]),
            [
                "neoc",
                "run",
                "--allow",
                "std:fs",
                "s.luau",
                "-A",
                "--allow=x",
                "b.luau",
                "--",
                "-v"
            ]
        );
        for kept in [
            &["neoc", "run", "s.luau"][..],
            &["neoc", "run", "s.luau", "--", "--flag"],
            &["neoc", "run", "s.luau", "--allow", "std:fs", "--no-prompt"],
            &["neoc", "run", "a.luau", "b.luau"],
            &["neoc", "run", "--flag", "s.luau"],
            &["neoc", "run", "-e", "print(1)", "--", "a"],
            &["neoc", "run"],
        ] {
            assert_eq!(line(kept), kept, "{kept:?}");
        }
    }

    #[test]
    fn neoc_allow_is_split_as_allow_is_and_blanks_are_ignored() {
        assert_eq!(allow_list("lib:http,std:fs"), ["lib:http", "std:fs"]);
        assert_eq!(
            allow_list(" @lute/io , ,@lute/fs,"),
            ["@lute/io", "@lute/fs"]
        );
        assert!(allow_list("").is_empty());
    }

    #[test]
    fn a_single_star_stays_in_one_folder_and_a_double_star_goes_through_them() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_string_lossy().into_owned();
        for file in ["t/a.luau", "t/sub/b.luau", "t/sub/deeper/c.luau"] {
            let path = dir.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        let names = |pattern: String| -> Vec<String> {
            glob_expand(&pattern)
                .unwrap()
                .iter()
                .map(|path| {
                    // Windows separates with `\`; compare the names as written below.
                    path.trim_start_matches(&root)
                        .replace('\\', "/")
                        .trim_start_matches('/')
                        .to_owned()
                })
                .collect()
        };
        assert_eq!(names(format!("{root}/t/*.luau")), ["t/a.luau"]);
        assert_eq!(
            names(format!("{root}/t/**/*.luau")),
            ["t/a.luau", "t/sub/b.luau", "t/sub/deeper/c.luau"]
        );
        assert_eq!(names(format!("{root}/t/*/*.luau")), ["t/sub/b.luau"]);
    }
}
