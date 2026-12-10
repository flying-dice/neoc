//! `neoc init`: a new project of one of four kinds, written from the templates in `templates/`.
//!
//! neoc only writes the files; it never runs cargo. A Rust project is what `cargo build --release` needs, and its
//! `.luaurc` names cargo's own output as the module's alias (`require("@<module>")`).
//!
//! Every kind is a list of template files; a file has a destination (which may name the project) and a body, and
//! both are rendered by [`render`], the one template engine here (`{{name}}` and the other variables of [`Vars`]).
//! The kinds share files instead of repeating them: `app-rust` writes the crate files under `rust/`, as `rust-lib`
//! writes them at the root.

use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};

/// Where an app keeps its crate when it has one (`--kind app-rust`).
const APP_CRATE_DIR: &str = "rust";

/// The kind of project to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Kind {
    /// A script and the modules it is allowed to load.
    App,
    /// A Luau library other scripts `require`.
    LuauLib,
    /// A native module in Rust, loaded by `require`.
    RustLib,
    /// An app that uses a Rust module of its own, in `rust/`.
    AppRust,
}

impl Kind {
    const ALL: [Self; 4] = [Self::App, Self::LuauLib, Self::RustLib, Self::AppRust];

    fn name(self) -> String {
        self.to_possible_value()
            .map_or_default(|v| v.get_name().to_owned())
    }

    fn summary(self) -> &'static str {
        match self {
            Self::App => "a script and the modules it may load",
            Self::LuauLib => "a Luau package other scripts require",
            Self::RustLib => "a native package built with Rust and Cargo",
            Self::AppRust => "an app with a Rust module of its own",
        }
    }

    /// The folder of the crate this kind writes, relative to the project.
    fn crate_dir(self) -> Option<&'static str> {
        match self {
            Self::RustLib => Some(""),
            Self::AppRust => Some(APP_CRATE_DIR),
            Self::App | Self::LuauLib => None,
        }
    }

    /// Whether the project's Luau is typed through the `neoc-types` package (the kinds with a `.luaurc`).
    fn is_typed(self) -> bool {
        matches!(self, Self::App | Self::LuauLib)
    }

    /// Whether the project is a module other scripts `require`, or has one: its name is a Luau and Rust identifier.
    fn has_module(self) -> bool {
        !matches!(self, Self::App)
    }

    /// The files of this kind, each with the folder it goes under.
    fn files(self) -> Vec<(&'static str, &'static File)> {
        let layers: &[(&str, &[File])] = match self {
            Self::App => &[("", APP), ("", LUAURC)],
            Self::LuauLib => &[("", LUAU_LIB), ("", LUAURC)],
            Self::RustLib => &[("", RUST_LIB), ("", RUST_PROJECT), ("", RUST_CRATE)],
            Self::AppRust => &[
                ("", APP_RUST),
                ("", RUST_PROJECT),
                (APP_CRATE_DIR, RUST_CRATE),
            ],
        };
        layers
            .iter()
            .flat_map(|(under, files)| files.iter().map(move |file| (*under, file)))
            .collect()
    }
}

/// One file of a template: where it goes and what it holds, both with `{{variables}}`.
struct File {
    dest: &'static str,
    body: &'static str,
}

macro_rules! file {
    ($dest:literal, $template:literal) => {
        File {
            dest: $dest,
            body: include_str!(concat!("../templates/", $template)),
        }
    };
}

/// The type definitions of the runtime APIs as a package the project installs (decision 040): the Lute dependency on
/// `neoc-types` at this neoc's version (`lute pkg install` puts it in `Packages/`), and what points luau-lsp at it, the
/// `.luaurc` aliases (which the runtime does not follow for `@neoc` and `@lute`, mounted whatever a project says) and
/// the editor's definitions file of the globals.
const LUAURC: &[File] = &[
    file!(".luaurc", "luaurc"),
    file!(".vscode/settings.json", "vscode/settings.json"),
    file!("loom.config.luau", "loom.config.luau"),
];
const APP: &[File] = &[
    file!("main.luau", "app/main.luau"),
    file!("greet.luau", "app/greet.luau"),
    file!("greet.test.lua", "app/greet.test.lua"),
    file!("neoc.json", "app/neoc.json"),
    file!("README.md", "app/README.md"),
];
const LUAU_LIB: &[File] = &[
    file!("init.luau", "luau-lib/init.luau"),
    file!(".gitattributes", "luau-lib/gitattributes"),
    file!(".gitignore", "luau-lib/gitignore"),
    file!("{{module}}.luau", "luau-lib/lib.luau"),
    file!("{{module}}.test.lua", "luau-lib/lib.test.lua"),
    file!("example.luau", "luau-lib/example.luau"),
    file!("neoc.json", "luau-lib/neoc.json"),
    file!("README.md", "luau-lib/README.md"),
];
/// The crate of a native module, which `rust-lib` and `app-rust` both write.
const RUST_CRATE: &[File] = &[
    file!("Cargo.toml", "rust-crate/Cargo.toml.in"),
    file!("src/lib.rs", "rust-crate/lib.rs"),
    file!(".gitignore", "rust-crate/gitignore"),
];
/// What a Rust project has at its root, wherever its crate is: the module its app is allowed to load, the alias that
/// leads to cargo's output (the file is `lib<module>.<ext>`, and `require` adds this platform's extension), and the
/// macOS link setting (cargo reads `.cargo/config.toml` from the folder it runs in and the ones above).
const RUST_PROJECT: &[File] = &[
    file!("neoc.json", "rust-neoc.json"),
    file!(".luaurc", "rust-luaurc"),
    // the config the SDK's own fixture is built with: the macOS link argument is written once
    File {
        dest: ".cargo/config.toml",
        body: include_str!("../../neoc-module/tests/fixture/.cargo/config.toml"),
    },
];
const RUST_LIB: &[File] = &[
    file!(".github/workflows/release.yml", "rust-lib/release.yml"),
    file!("bench/kit.toml", "rust-lib/kit.toml"),
    file!("types/{{module}}.d.luau", "rust-lib/types.d.luau"),
    file!("example.luau", "rust-lib/example.luau"),
    file!("README.md", "rust-lib/README.md"),
];
const APP_RUST: &[File] = &[
    file!("main.luau", "app-rust/main.luau"),
    file!("README.md", "app-rust/README.md"),
];

/// The variables a template may use: a name and what it stands for.
pub type Vars<'a> = [(&'a str, &'a str)];

/// `text` with each `{{variable}}` replaced. A variable that is not in `vars` is left as it is.
#[must_use]
pub fn render(text: &str, vars: &Vars<'_>) -> String {
    vars.iter().fold(text.to_owned(), |text, (name, value)| {
        text.replace(&format!("{{{{{name}}}}}"), value)
    })
}

/// `neoc init`.
#[derive(Debug, Args)]
pub struct Init {
    /// The folder to write the project in (made if it is not there).
    #[arg(default_value = ".")]
    pub dir: PathBuf,
    /// What to start. Asked at a terminal when left out.
    #[arg(long, value_enum)]
    pub kind: Option<Kind>,
    /// The project's name. Default: the folder's. A module's name is this with `-` as `_`.
    #[arg(long)]
    pub name: Option<String>,
}

/// The name a folder gives the project: its own, as `cargo new` does.
pub fn folder_name(dir: &Path) -> Result<String, String> {
    let absolute = std::path::absolute(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    absolute
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| "the folder has no name to take the project's from: pass --name".to_owned())
}

/// Words a module cannot be named: the keywords of Rust (strict and reserved, as the name is a function's and a
/// crate's) and of Luau, and the crates the module depends on, which its package would collide with.
const NOT_A_NAME: &[&str] = &[
    "as",
    "break",
    "const",
    "continue",
    "crate",
    "else",
    "enum",
    "extern",
    "false",
    "fn",
    "for",
    "if",
    "impl",
    "in",
    "let",
    "loop",
    "match",
    "mod",
    "move",
    "mut",
    "pub",
    "ref",
    "return",
    "self",
    "static",
    "struct",
    "super",
    "trait",
    "true",
    "type",
    "unsafe",
    "use",
    "where",
    "while",
    "async",
    "await",
    "dyn",
    "abstract",
    "become",
    "box",
    "do",
    "final",
    "macro",
    "override",
    "priv",
    "try",
    "typeof",
    "unsized",
    "virtual",
    "yield",
    "gen", // Rust
    "and",
    "elseif",
    "end",
    "function",
    "local",
    "nil",
    "not",
    "or",
    "repeat",
    "then",
    "until",
    "export", // Luau
    "mlua",
    "neoc_module",
    "std",
    "core",
    "alloc",
    "_",
];

/// The module's name for a project name, or why it cannot be one. The one identifier is the Cargo package, the
/// library and the Lua module (`luaopen_<name>`), so it is valid in Rust and in Luau.
fn module_name(name: &str) -> Result<String, String> {
    let module = name.replace('-', "_");
    let cannot = |why: &str| Err(format!("`{name}` cannot name a module: {why} (--name)"));
    if !module
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
        || module.is_empty()
    {
        return cannot("use letters, digits, `_` and `-`");
    }
    if module.starts_with(|c: char| c.is_ascii_digit()) {
        return cannot("it starts with a digit");
    }
    if NOT_A_NAME.contains(&module.as_str()) {
        return cannot(&format!(
            "`{module}` is a keyword, or a name the crate would collide with"
        ));
    }
    Ok(module)
}

/// Asks which kind at a terminal: its number or its name.
fn pick_kind(input: &mut impl BufRead, output: &mut impl Write) -> Result<Kind, String> {
    let io = |e: std::io::Error| e.to_string();
    writeln!(output, "What do you want to make?").map_err(io)?;
    for (i, kind) in Kind::ALL.iter().enumerate() {
        writeln!(output, "  {}. {:<9} {}", i + 1, kind.name(), kind.summary()).map_err(io)?;
    }
    loop {
        write!(output, "> ").map_err(io)?;
        output.flush().map_err(io)?;
        let mut line = String::new();
        if input.read_line(&mut line).map_err(io)? == 0 {
            return Err("no kind chosen".into());
        }
        let answer = line.trim();
        let chosen = answer
            .parse::<usize>()
            .ok()
            .and_then(|n| Kind::ALL.get(n.wrapping_sub(1)).copied());
        if let Some(kind) =
            chosen.or_else(|| Kind::ALL.iter().copied().find(|k| k.name() == answer))
        {
            return Ok(kind);
        }
        writeln!(output, "  1-4, or a name from the list").map_err(io)?;
    }
}

/// Writes the project. Refuses to overwrite: when any file is there already, nothing is written.
///
/// # Errors
/// The kind is missing and there is no terminal to ask at, the name cannot be a module's, a file exists, or a file
/// cannot be written.
pub fn run(args: &Init) -> Result<(), String> {
    run_with_pin(args, env!("NEOC_RELEASE_TAG"), env!("NEOC_GIT_REV"))
}

fn run_with_pin(args: &Init, tag: &str, revision: &str) -> Result<(), String> {
    let kind = match args.kind {
        Some(kind) => kind,
        None if std::io::stdin().is_terminal() => {
            pick_kind(&mut std::io::stdin().lock(), &mut std::io::stderr())?
        }
        None => return Err("say what to make with --kind app|luau-lib|rust-lib|app-rust".into()),
    };
    let name = match &args.name {
        Some(name) => name.clone(),
        None => folder_name(&args.dir)?,
    };
    let module = if kind.has_module() {
        module_name(&name)?
    } else {
        String::new()
    };
    let crate_dir = match kind.crate_dir() {
        Some("") | None => String::new(),
        Some(dir) => format!("{dir}/"),
    };
    let dependency = if kind.crate_dir().is_some() {
        neoc_module_dependency(&args.dir.join(&crate_dir), tag, revision)?
    } else {
        String::new()
    };
    let (types_rev, types_dir) = types_pin(tag, revision, env!("CARGO_PKG_VERSION"));
    let (runtime_ref, runtime, source_pin) = if kind == Kind::RustLib {
        workflow_pin(tag, revision, env!("CARGO_PKG_VERSION"))?
    } else {
        Default::default()
    };
    let vars = [
        ("name", name.as_str()),
        ("module", module.as_str()),
        ("neoc_module_dependency", dependency.as_str()),
        ("crate_dir", crate_dir.as_str()),
        ("runtime", runtime),
        ("runtime_ref", runtime_ref.as_str()),
        ("source_pin", source_pin.as_str()),
        ("types_rev", types_rev.as_str()),
        ("types_dir", types_dir.as_str()),
        ("repository", env!("CARGO_PKG_REPOSITORY")),
    ];
    let written = write(&args.dir, kind, &vars)?;
    println!("wrote {} files in {}:", written.len(), args.dir.display());
    for file in written {
        println!("  {}", file.display());
    }
    if kind.is_typed() {
        println!(
            "run `lute pkg install` in {} to install the type definitions your editor reads (neoc-types {types_rev}, \
             as loom.config.luau says)",
            args.dir.display()
        );
        if tag.is_empty() && !revision.is_empty() {
            println!(
                "note: this neoc is a development build, so neoc-types is pinned to its commit {types_rev}. Push that \
                 commit to the repository first: until it is there, `lute pkg install` cannot fetch it. A release \
                 neoc pins its types-v tag instead."
            );
        }
    }
    // only a kind with a crate has a manifest the pin is in
    if kind.crate_dir().is_some()
        && let Some(note) = unpublished_revision_note(&dependency)
    {
        println!("{note}");
    }
    Ok(())
}

fn check_source_commit(revision: &str) -> Result<(), String> {
    if revision.len() == 40
        && revision
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Ok(());
    }
    Err("this neoc build needs a full Git commit for the native SDK; use a released neoc or rebuild it with NEOC_GIT_REV set to the 40 lowercase hexadecimal characters of its source commit".into())
}

/// The release workflow and the runtime it uses must come from the same SDK pin.
fn workflow_pin<'a>(
    release: &'a str,
    revision: &str,
    version: &'a str,
) -> Result<(String, &'a str, String), String> {
    if !release.is_empty() {
        return Ok((
            release.to_owned(),
            release.trim_start_matches('v'),
            String::new(),
        ));
    }
    check_source_commit(revision)?;
    Ok((
        revision.to_owned(),
        version,
        format!("      source-revision: \"{revision}\"\n"),
    ))
}

/// The dependency line (`path = ...`, `git = ..., tag = ...` or `git = ..., rev = ...`) for the `neoc-module` crate of a
/// crate to be written in `crate_dir`: a path, relative to it, when it is inside the checkout this `neoc` was built
/// from, so the project follows the checkout; anywhere else, the repository at the release tag this `neoc` was built
/// for (`NEOC_RELEASE_TAG`, which the release workflow sets), else at the revision it was built from, so a module is
/// built against the neoc that scaffolded it.
fn neoc_module_dependency(crate_dir: &Path, tag: &str, revision: &str) -> Result<String, String> {
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .and_then(resolved);
    let dir = resolved(crate_dir);
    let module = checkout
        .as_ref()
        .map(|root| root.join("crates/neoc-module"))
        .filter(|module| module.join("Cargo.toml").is_file());
    if let (Some(root), Some(dir), Some(module)) = (checkout, dir, module)
        && dir.starts_with(&root)
        && let Some(path) = relative(&dir, &module)
    {
        // Joined with `/`, which Cargo reads on every platform, so the manifest is the same wherever it was made.
        let path: Vec<_> = path
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect();
        return Ok(format!("path = {:?}", path.join("/")));
    }
    git_dependency(env!("CARGO_PKG_REPOSITORY"), tag, revision)
}

/// The revision of the `neoc-types` package that matches this neoc, and the folder of the project that holds its
/// definitions once `lute pkg install` has put it in `Packages/` (decision 040). A release (`tag`, `v0.4.0`) pins the
/// tag it publishes beside its own, `types-v0.4.0`, a commit holding only the definitions. A development build pins
/// the commit it was built from (`rev`), whose definitions are in `tooling/neoc-types/types`; that commit must be on
/// GitHub for `lute pkg install` to fetch it. Both never move. A build with neither pins the tag of its version.
fn types_pin(tag: &str, rev: &str, version: &str) -> (String, String) {
    if tag.is_empty() && !rev.is_empty() {
        return (
            rev.to_owned(),
            format!("Packages/neoc-types@{rev}/tooling/neoc-types/types"),
        );
    }
    let tag = if tag.is_empty() {
        format!("types-v{version}")
    } else {
        format!("types-{tag}")
    };
    let dir = format!("Packages/neoc-types@{tag}");
    (tag, dir)
}

/// The git dependency a build of neoc outside the checkout pins: its release tag (`v0.3.0`, published, so a fresh
/// scaffold builds), else the commit it was built from (a development build: that commit must be on GitHub for a
/// fresh scaffold to build).
fn git_dependency(repository: &str, tag: &str, rev: &str) -> Result<String, String> {
    if tag.is_empty() {
        check_source_commit(rev)?;
        Ok(format!("git = {repository:?}, rev = {rev:?}"))
    } else {
        Ok(format!("git = {repository:?}, tag = {tag:?}"))
    }
}

/// What to tell the person about the revision a dependency line pins, when it is a development build's commit: a
/// release pins a tag, which is published, and a path needs nothing.
fn unpublished_revision_note(dependency: &str) -> Option<String> {
    let rev = dependency.split("rev = \"").nth(1)?.split('"').next()?;
    Some(format!(
        "note: this neoc is a development build, so neoc-module is pinned to its commit {rev}. Push that commit to \
         the repository first: until it is there, `cargo build` cannot fetch neoc-module. A release neoc pins its \
         release tag instead."
    ))
}

/// `path` made absolute with links resolved as far as it exists (a folder not made yet is its nearest folder that is,
/// and the rest).
fn resolved(path: &Path) -> Option<PathBuf> {
    let absolute = std::path::absolute(path).ok()?;
    let existing = absolute.ancestors().find(|ancestor| ancestor.exists())?;
    Some(
        existing
            .canonicalize()
            .ok()?
            .join(absolute.strip_prefix(existing).ok()?),
    )
}

/// The path that leads from the folder `from` to `to`, both absolute: `../..`s, then what is left of `to`.
fn relative(from: &Path, to: &Path) -> Option<PathBuf> {
    let (from, to): (Vec<_>, Vec<_>) = (from.components().collect(), to.components().collect());
    let shared = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    (shared > 0).then(|| {
        let up = std::iter::repeat_n(std::path::Component::ParentDir, from.len() - shared);
        up.chain(to[shared..].iter().copied()).collect()
    })
}

/// Refuses `folder` unless it is a real folder: a link (or, on Windows, a junction or any other reparse point) could
/// lead the files outside the project.
fn own_folder(folder: &Path) -> Result<(), String> {
    let meta =
        std::fs::symlink_metadata(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    if meta.file_type().is_symlink() || is_reparse_point(&meta) {
        return Err(format!(
            "{}: is a link, and nothing is written through it",
            folder.display()
        ));
    }
    if !meta.is_dir() {
        return Err(format!("{}: is not a folder", folder.display()));
    }
    Ok(())
}

#[cfg(windows)]
fn is_reparse_point(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    /// `FILE_ATTRIBUTE_REPARSE_POINT`: a junction, a link, a mount point.
    const REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_meta: &std::fs::Metadata) -> bool {
    false
}

/// Writes `kind`'s files under `dir`, rendered with `vars`; returns them, relative to `dir`.
fn write(dir: &Path, kind: Kind, vars: &Vars<'_>) -> Result<Vec<PathBuf>, String> {
    let targets: Vec<(PathBuf, String)> = kind
        .files()
        .into_iter()
        .map(|(under, file)| {
            (
                Path::new(under).join(render(file.dest, vars)),
                render(file.body, vars),
            )
        })
        .collect();
    // a folder on the way to a file (`.vscode`, `src`) that is a link could lead the file outside the project
    for (path, _) in &targets {
        let mut folder = dir.to_path_buf();
        for part in path.parent().into_iter().flat_map(Path::components) {
            folder.push(part);
            if std::fs::symlink_metadata(&folder).is_ok() {
                own_folder(&folder)?;
            }
        }
    }
    // a link at a file's own place, even one to nothing, is taken: it is never written through
    let taken: Vec<String> = targets
        .iter()
        .filter(|(path, _)| std::fs::symlink_metadata(dir.join(path)).is_ok())
        .map(|(path, _)| path.display().to_string())
        .collect();
    if !taken.is_empty() {
        return Err(format!(
            "already there, and not overwritten: {}",
            taken.join(", ")
        ));
    }
    for (path, body) in &targets {
        let file = dir.join(path);
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&file, body).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(targets.into_iter().map(|(path, _)| path).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_are_replaced_and_unknown_ones_stay() {
        assert_eq!(
            render("{{name}}.luau {{other}}", &[("name", "a")]),
            "a.luau {{other}}"
        );
    }

    #[test]
    fn a_module_is_named_with_underscores_for_hyphens_and_is_an_identifier_in_rust_and_luau() {
        assert_eq!(module_name("my-lib"), Ok("my_lib".to_owned()));
        assert!(
            module_name("9lives")
                .unwrap_err()
                .contains("starts with a digit")
        );
        for bad in ["a.b", "", "fn", "end", "self", "mlua", "my lib"] {
            assert!(module_name(bad).is_err(), "{bad}");
        }
        assert!(module_name("end").unwrap_err().contains("keyword"));
    }

    #[test]
    fn the_kind_is_chosen_by_number_or_name_and_asked_again_on_nonsense() {
        let mut out = Vec::new();
        assert_eq!(
            pick_kind(&mut "3\n".as_bytes(), &mut out),
            Ok(Kind::RustLib)
        );
        assert_eq!(
            pick_kind(&mut "nope\n9\napp-rust\n".as_bytes(), &mut out),
            Ok(Kind::AppRust)
        );
        assert!(pick_kind(&mut "".as_bytes(), &mut out).is_err());
    }

    #[test]
    fn the_module_dependency_is_a_relative_path_inside_the_checkout_and_the_pinned_git_revision_outside()
     {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let inside = neoc_module_dependency(
            &root.join("target/init-tests/not-there-yet/my-crate"),
            "",
            "",
        )
        .unwrap();
        let path = inside
            .strip_prefix("path = \"")
            .and_then(|rest| rest.strip_suffix('"'))
            .expect(&inside);
        assert_eq!(path, "../../../../crates/neoc-module", "{inside}");
        let outside = neoc_module_dependency(
            &std::env::temp_dir().join("a-project"),
            "",
            &"ab".repeat(20),
        )
        .unwrap();
        assert!(
            outside.starts_with("git = \"") && !outside.contains("path"),
            "{outside}"
        );
    }

    #[test]
    fn a_release_workflow_uses_the_same_tag_or_immutable_revision_as_its_sdk() {
        let revision = "ab".repeat(20);
        assert_eq!(
            workflow_pin("v1.2.3", "abc", "0.3.0").unwrap(),
            ("v1.2.3".into(), "1.2.3", String::new())
        );
        assert_eq!(
            workflow_pin("", &revision, "0.3.0").unwrap(),
            (
                revision.clone(),
                "0.3.0",
                format!("      source-revision: \"{revision}\"\n")
            )
        );
        assert!(workflow_pin("", "", "0.3.0").is_err());
    }

    #[test]
    fn missing_provenance_leaves_the_destination_untouched_and_explains_the_fix() {
        let directory = tempfile::tempdir().unwrap();
        let dst = directory.path().join("greeting");
        let args = Init {
            dir: dst.clone(),
            kind: Some(Kind::RustLib),
            name: None,
        };
        for revision in [
            "",
            "abc",
            "refs/heads/main",
            &"AB".repeat(20),
            &"z0".repeat(20),
        ] {
            let diagnostic = run_with_pin(&args, "", revision).unwrap_err();
            assert!(diagnostic.contains("NEOC_GIT_REV"), "{diagnostic}");
            assert!(!dst.exists());
        }
        let revision = "ab".repeat(20);
        run_with_pin(&args, "", &revision).unwrap();
        assert!(
            std::fs::read_to_string(dst.join(".github/workflows/release.yml"))
                .unwrap()
                .contains(&format!("@{revision}"))
        );
    }

    #[test]
    fn a_release_pins_its_tag_and_a_development_build_its_commit() {
        let repository = "https://github.com/flying-dice/neoc";
        let revision = "ab".repeat(20);
        assert_eq!(
            git_dependency(repository, "v0.3.0", "abc123").unwrap(),
            format!("git = {repository:?}, tag = \"v0.3.0\"")
        );
        assert_eq!(
            git_dependency(repository, "", &revision).unwrap(),
            format!("git = {repository:?}, rev = {revision:?}")
        );
        assert!(git_dependency(repository, "", "").is_err());
    }

    #[test]
    fn only_a_pinned_commit_gets_the_push_it_first_note() {
        let note = unpublished_revision_note("git = \"https://x\", rev = \"abc123\"").unwrap();
        assert!(
            note.contains("abc123") && note.contains("Push that commit"),
            "{note}"
        );
        assert_eq!(
            unpublished_revision_note("git = \"https://x\", tag = \"v0.3.0\""),
            None
        );
        assert_eq!(unpublished_revision_note("path = \"../neoc-module\""), None);
    }

    #[test]
    fn relative_paths_climb_out_of_the_folder_and_down_to_the_target() {
        assert_eq!(
            relative(Path::new("/r/a/b"), Path::new("/r/c")),
            Some(PathBuf::from("../../c"))
        );
        assert_eq!(
            relative(Path::new("/r"), Path::new("/r/c/d")),
            Some(PathBuf::from("c/d"))
        );
    }

    #[test]
    fn nothing_is_written_over_what_is_there() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("README.md"), "mine").unwrap();
        let err = write(dir.path(), Kind::App, &[("name", "x")]).unwrap_err();
        assert!(err.contains("README.md"), "{err}");
        assert!(!dir.path().join("main.luau").exists());
    }

    #[cfg(unix)]
    #[test]
    fn nothing_is_written_through_a_folder_or_a_file_that_is_a_link() {
        let elsewhere = tempfile::tempdir().unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), dir.path().join(".vscode")).unwrap();
        let err = write(dir.path(), Kind::App, &[("name", "x")]).unwrap_err();
        assert!(
            err.contains(".vscode") && err.contains("is a link"),
            "{err}"
        );
        assert_eq!(std::fs::read_dir(elsewhere.path()).unwrap().count(), 0);
        assert!(!dir.path().join("main.luau").exists());

        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(
            elsewhere.path().join("nothing-yet"),
            dir.path().join("README.md"),
        )
        .unwrap();
        let err = write(dir.path(), Kind::App, &[("name", "x")]).unwrap_err();
        assert!(err.contains("README.md"), "a dangling link is taken: {err}");
        assert!(!elsewhere.path().join("nothing-yet").exists());
    }

    #[test]
    fn the_types_are_pinned_to_the_release_types_tag_else_the_commit_whose_tooling_holds_them() {
        assert_eq!(
            types_pin("v0.4.0", "abc123", "0.4.0"),
            (
                "types-v0.4.0".into(),
                "Packages/neoc-types@types-v0.4.0".into()
            )
        );
        assert_eq!(
            types_pin("", "abc123", "0.4.0"),
            (
                "abc123".into(),
                "Packages/neoc-types@abc123/tooling/neoc-types/types".into()
            )
        );
        assert_eq!(
            types_pin("", "", "0.4.0"),
            (
                "types-v0.4.0".into(),
                "Packages/neoc-types@types-v0.4.0".into()
            )
        );
    }

    #[test]
    fn a_luau_project_depends_on_the_types_at_this_neocs_version_and_points_its_editor_at_them() {
        let dir = tempfile::tempdir().unwrap();
        let vars = [
            ("name", "x"),
            ("types_rev", "types-v9.9.9"),
            ("types_dir", "Packages/neoc-types@types-v9.9.9"),
            ("repository", "https://github.com/o/r"),
        ];
        write(dir.path(), Kind::App, &vars).unwrap();
        let read = |path: &str| std::fs::read_to_string(dir.path().join(path)).unwrap();
        let loom = read("loom.config.luau");
        assert!(
            loom.contains("name = \"neoc-types\"") && loom.contains("rev = \"types-v9.9.9\""),
            "{loom}"
        );
        assert!(
            loom.contains("source = \"https://github.com/o/r\""),
            "{loom}"
        );
        let types = "Packages/neoc-types@types-v9.9.9";
        assert!(
            read(".luaurc").contains(&format!("\"./{types}/neoc\"")),
            "{}",
            read(".luaurc")
        );
        assert!(read(".vscode/settings.json").contains(&format!("\"{types}/globals.d.luau\"")));
    }

    #[test]
    fn app_rust_holds_the_crate_of_a_rust_lib_under_rust() {
        let files: Vec<String> = Kind::AppRust
            .files()
            .iter()
            .map(|(under, f)| format!("{under}/{}", f.dest))
            .collect();
        assert!(files.contains(&"rust/src/lib.rs".to_owned()), "{files:?}");
        assert!(files.contains(&"/main.luau".to_owned()), "{files:?}");
    }

    #[test]
    fn a_rust_project_names_cargos_output_as_the_modules_alias() {
        let config = |kind: Kind, crate_dir: &str| {
            let (_, file) = kind
                .files()
                .into_iter()
                .find(|(_, f)| f.dest == ".luaurc")
                .unwrap();
            // a checkout on Windows may give the template CRLF line ends
            render(file.body, &[("module", "fast"), ("crate_dir", crate_dir)]).replace("\r\n", "\n")
        };
        assert_eq!(
            config(Kind::RustLib, ""),
            "{ \"aliases\": { \"fast\": \"./target/release/libfast\" } }\n"
        );
        assert!(config(Kind::AppRust, "rust/").contains("\"./rust/target/release/libfast\""));
    }
}
