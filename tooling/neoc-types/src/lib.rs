//! The type definitions of every runtime API, one Luau file per module (decision 035 of neoc's requirements): what
//! luau-lsp reads to type `require("@neoc/fs")`, `require("@lute/fs")` and neoc's globals.
//!
//! [`tree`] is the whole set, each file under the folder an alias points at:
//!
//! - `neoc/<m>.luau`, one per `@neoc/<m>`, generated from the schema mlua-ir reads from the modules' Rust. Each is a
//!   Luau module, as Lute's own definitions are: its types are exported under their short names (`fs.Metadata`),
//!   then the module's table is typed and returned. A type of another module comes in through `require("./<m>")`.
//! - `lute/<m>.luau`, Lute's own definitions of its native modules, copied from the pinned release with `any` in
//!   what a function returns written `unknown`, and Lute's licence notice beside them (`lute/LICENSE`).
//! - `globals.d.luau`, a definitions file (`--definitions`) of the globals neoc adds to Luau's own (`_NEOC_ARGS`,
//!   `package`, `collectgarbage`), and of `assert` as
//!   neoc's raises a message of any type (an error a call returned, a table).
//!
//! The files are written for luau-lsp's new solver, which Lute's own definitions need too: a getter-only field of a
//! userdata is `read`.
//!
//! A project points `.luaurc` aliases at `neoc` and `lute` (the runtime mounts `@neoc` and `@lute` whatever the project's
//! aliases say, so the aliases only reach the editor) and its editor's definition files at `globals.d.luau`. The tree
//! is committed at `tooling/neoc-types/types`, and a test fails when it is not what the modules' source generates.
//!
//! That folder is the `neoc-types` package, outside the runtime (decision 040): each release tags it on its own as
//! `types-vX.Y.Z`, a commit holding only these files, which a project installs with `lute pkg install`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use mlua_ir::ir::{Field, Function, Ir, Module, ModuleKind, Param, Returns, Ty, TypeBody, TypeDef};
use mlua_ir_gen::luau::{returns, ty, type_def};

/// The folder of `@neoc/*` in the tree.
pub const NEOC: &str = "neoc";
/// The folder of `@lute/*` in the tree.
pub const LUTE: &str = "lute";
/// The definitions file of the globals.
pub const GLOBALS: &str = "globals.d.luau";

/// The globals neoc adds to Luau's own (luau-lsp's standard platform types those), and `assert` as neoc has it.
const GLOBALS_FILE: &str = "\
-- The globals neoc adds to Luau's own. A definitions file: point luau-lsp at it with `--definitions` or the
-- editor's `luau-lsp.types.definitionFiles`.

--- The script's arguments, every argument after the script as written, counted from 1; `nil` when none were given.
--- `@lute/process.args` holds the same, after what was run.
declare _NEOC_ARGS: { string }?

--- Runs a full garbage collection (`\"collect\"`, the default) and returns nothing, or returns the heap's size in whole
--- KiB (`\"count\"`), as Luau's command line has it. Lute has no `collectgarbage`; an embedder may only count.
declare collectgarbage: ((option: \"collect\"?) -> ()) & ((option: \"count\") -> number)

--- Lua 5.1's module table, which neoc keeps for scripts that load their own modules by name (`require(\"greet\")`).
declare package: {
	--- Where `require(name)` looks for a Luau or Lua file: `;`-separated templates in which `?` is the name.
	path: string,
	--- Where `require(name)` looks for a native library: `;`-separated templates in which `?` is the name.
	cpath: string,
	--- The modules loaded so far, by the name they were required by.
	loaded: { [string]: unknown },
	--- Loaders of modules by name, tried before the files.
	preload: { [string]: (name: string) -> ...any },
	--- The searchers `require(name)` tries in turn.
	loaders: { (name: string) -> ...any },
	--- The function `symbol` of the native library at `path`, or with `\"*\"` only links the library and returns `true`.
	--- When it cannot: `nil`, why, and the stage that failed: `\"absent\"` (no native libraries here), `\"open\"` (the
	--- library) or `\"init\"` (the symbol).
	loadlib: ((path: string, symbol: \"*\") -> (true?, string?, (\"absent\" | \"open\")?))
		& ((path: string, symbol: string) -> (((...any) -> ...any)?, string?, (\"absent\" | \"open\" | \"init\")?)),
	--- Gives `module` the globals for what it does not hold itself.
	seeall: (module: { [any]: any }) -> (),
}

--- Returns its arguments when `value` is neither `nil` nor `false`; otherwise raises `message`, whatever it is. A
--- message that is not a string is raised as it is, so `assert(fs.read(path))` raises the error the call returned.
--- (luau-lsp's own `assert` takes only a string message.)
declare assert: (<T>(value: T?) -> T) & (<T, M, A...>(value: T?, message: M, A...) -> (T, M, A...))
";

/// What a stream is, declared in each module that uses one (`mlua_ir::Stream<T, E>`).
const STREAM: &str = "\
--- A stream of `T` that may end in an error `E`.
type mlua_Stream<T, E> = {
\t--- The next item: `(item, nil)`, `(nil, error)`, or `(nil, nil)` at the end. Yields while it waits.
\tnext: (self: mlua_Stream<T, E>) -> (T?, E?),
\t--- An iterator over the items for a `for` loop: the stream's error is raised.
\titems: (self: mlua_Stream<T, E>) -> () -> T?,
\t--- Stops reading: later `next` calls return `(nil, nil)`.
\tclose: (self: mlua_Stream<T, E>) -> (),
}
";

const KEYWORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local", "nil",
    "not", "or", "repeat", "return", "then", "true", "until", "while", "continue",
];

/// Every file of the type definitions, as its path in the tree (`/`-separated) and its text, in path order.
#[must_use]
pub fn tree() -> Vec<(String, String)> {
    let ir = neoc_vm::declarations::schema();
    let mut files: Vec<(String, String)> = ir
        .modules
        .iter()
        .filter(|module| module.kind == ModuleKind::Require)
        .filter_map(|module| {
            Some((format!("{NEOC}/{}.luau", local_name(&module.name)?), module_file(&ir, module)))
        })
        .collect();
    files.extend(lute_definitions().into_iter().map(|(path, text)| (format!("{LUTE}/{path}"), text)));
    files.push((format!("{LUTE}/LICENSE"), lute_file("LICENSE")));
    files.push((GLOBALS.to_owned(), GLOBALS_FILE.to_owned()));
    files.sort();
    files
}

/// The checkout of the Lute release neoc pins (the `lute` submodule of `neoc-vm-lute`). Read from here, at generation
/// time, so the runtime carries none of it.
const LUTE_CHECKOUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/neoc-vm-lute/lute");

/// The text of `path` in the pinned Lute checkout, with `\n` line endings: a checkout on Windows may end the
/// submodule's lines with `\r\n`, and the set is the same on every host.
#[allow(clippy::panic, reason = "a generator without the pinned Lute checkout has nothing to generate from")]
fn lute_file(path: &str) -> String {
    let file = std::path::Path::new(LUTE_CHECKOUT).join(path);
    std::fs::read_to_string(&file)
        .unwrap_or_else(|why| {
            panic!("{} cannot be read (is the lute submodule checked out?): {why}", file.display())
        })
        .replace("\r\n", "\n")
}

/// Lute's own type definitions of its native modules (`definitions/` of the pinned release, as read), each as its
/// path under that folder (`/`-separated, such as `fs.luau` or `net/init.luau`) and its text, in path order.
#[allow(clippy::panic, reason = "a generator without the pinned Lute checkout has nothing to generate from")]
fn lute_definitions() -> Vec<(String, String)> {
    let root = std::path::Path::new(LUTE_CHECKOUT).join("definitions");
    let mut pending = vec![root.clone()];
    let mut files = Vec::new();
    while let Some(dir) = pending.pop() {
        let entries = std::fs::read_dir(&dir).unwrap_or_else(|why| {
            panic!("{} cannot be read (is the lute submodule checked out?): {why}", dir.display())
        });
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "luau") {
                let inside = path.strip_prefix(&root).unwrap_or(&path);
                let name: Vec<_> =
                    inside.components().map(|part| part.as_os_str().to_string_lossy()).collect();
                let name = name.join("/");
                files.push((name.clone(), lute_results_unknown(&lute_file(&format!("definitions/{name}")))));
            }
        }
    }
    files.sort();
    files
}

/// Lute's definitions with what a function hands back to the script typed `unknown` where Lute wrote `any` (a `@lute/vm`
/// child's exports, the function `luau.load` returns), as the `@neoc/*` results are (see [`unknown_out`]). Nothing else
/// changes: the parameters, the types and the comments stay as Lute wrote them.
fn lute_results_unknown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        match line.strip_prefix("function ").and_then(|_| results_at(line)) {
            Some(at) => {
                out.push_str(&line[..at]);
                out.push_str(&unknown_out(&line[at..]));
            }
            None => out.push_str(line),
        }
    }
    out
}

/// Where the results begin in a one-line `function name(parameters): results` declaration: just after the `)` that
/// closes its parameters. `None` when the line declares none.
fn results_at(line: &str) -> Option<usize> {
    let open = line.find('(')?;
    let mut depth = 0usize;
    for (i, c) in line[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    let after = open + i + 1;
                    return line[after..].starts_with(':').then_some(after);
                }
            }
            _ => {}
        }
    }
    None
}

/// The name of `@neoc/<m>`'s file and of the local that holds it in another module's file: `<m>`. `None` for a module
/// outside `@neoc/`.
fn local_name(module: &str) -> Option<&str> {
    module.strip_prefix("@neoc/").filter(|name| is_identifier(name) && !KEYWORDS.contains(name))
}

/// The file of one `@neoc/*` module.
fn module_file(ir: &Ir, module: &Module) -> String {
    let own: Vec<&TypeDef> =
        ir.types.iter().filter(|def| def.module.as_deref() == Some(&module.name)).collect();
    let mut body = String::new();
    for def in &own {
        body.push_str(&match &def.body {
            TypeBody::Object { fields, methods, statics } => object(def, fields, methods, statics),
            _ => type_def(def),
        });
        body.push('\n');
    }
    body.push_str(&module_table(module));

    // the qualified names the IR writes become the short names here, and `<m>.<short>` for another module's
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut imports: BTreeSet<&str> = BTreeSet::new();
    for def in &ir.types {
        let Some(owner) = def.module.as_deref() else { continue };
        if owner == module.name {
            names.insert(def.name.clone(), def.short_name.clone());
            names.insert(format!("{}Statics", def.name), format!("{}Statics", def.short_name));
            names.insert(format!("{}Kind", def.name), format!("{}Kind", def.short_name));
        } else if let Some(local) = local_name(owner)
            && mentions(&body, &def.name)
        {
            imports.insert(local);
            names.insert(def.name.clone(), format!("{local}.{}", def.short_name));
            names.insert(format!("{}Statics", def.name), format!("{local}.{}Statics", def.short_name));
        }
    }
    let body = renamed(&body, &names);

    let mut out = format!(
        "--!strict\n-- GENERATED from the schema of neoc {} (mlua-ir). Do not edit: regenerate with\n\
         -- NEOC_REGENERATE=1 cargo test -p neoc-types --lib\n\
         -- The types of `require(\"{}\")`.\n",
        ir.version, module.name
    );
    for local in &imports {
        let _ = writeln!(out, "local {local} = require(\"./{local}\")");
    }
    out.push('\n');
    if body.contains("mlua_Stream") {
        out.push_str(STREAM);
        out.push('\n');
    }
    out.push_str(&body);
    out
}

/// The module's table, typed, and returned.
fn module_table(module: &Module) -> String {
    let local = local_name(&module.name).unwrap_or("module");
    let mut out = String::new();
    doc(&mut out, module.doc.as_deref(), "");
    let _ = writeln!(out, "local {local}: {{");
    for c in &module.constants {
        doc(&mut out, c.doc.as_deref(), "\t");
        let _ = writeln!(out, "\t{}: {},", key(&c.name), unknown_out(&ty(&c.ty)));
    }
    for o in &module.objects {
        let _ = writeln!(out, "\t{}: {}Statics,", key(&o.name), o.type_name);
    }
    for f in &module.functions {
        doc(&mut out, function_doc(f).as_deref(), "\t");
        let _ = writeln!(out, "\t{}: {},", key(&f.name), function_type(&f.params, &f.returns, None));
    }
    let _ = writeln!(out, "}} = nil :: any\n\nreturn {local}");
    out
}

/// A userdata, as a table type with its fields and `self` methods (a module file cannot declare an extern type), and
/// its statics as `<type>Statics`.
fn object(def: &TypeDef, fields: &[Field], methods: &[Function], statics: &[Function]) -> String {
    let name = &def.name;
    let mut out = String::new();
    doc(&mut out, def.doc.as_deref(), "");
    let _ = writeln!(out, "export type {name} = {{");
    for f in fields {
        doc(&mut out, f.doc.as_deref(), "\t");
        // a getter-only field cannot be assigned: `read` says so to luau-lsp's new solver
        let access = if f.readonly { "read " } else { "" };
        let _ = writeln!(out, "\t{access}{}: {},", key(&f.name), unknown_out(&ty(&f.ty)));
    }
    for m in methods {
        doc(&mut out, function_doc(m).as_deref(), "\t");
        let _ = writeln!(out, "\t{}: {},", key(&m.name), function_type(&m.params, &m.returns, Some(name)));
    }
    out.push_str("}\n");
    if !statics.is_empty() {
        let _ = writeln!(out, "\n--- The statics of `{name}`.\nexport type {name}Statics = {{");
        for s in statics {
            doc(&mut out, function_doc(s).as_deref(), "\t");
            let _ = writeln!(out, "\t{}: {},", key(&s.name), function_type(&s.params, &s.returns, None));
        }
        out.push_str("}\n");
    }
    out
}

/// The doc a declaration shows: the Rust doc, then what the signature cannot say (it yields, it raises).
fn function_doc(f: &Function) -> Option<String> {
    let mut lines: Vec<String> = f.doc.iter().cloned().collect();
    if f.is_async {
        lines.push("Yields the calling coroutine while it waits.".to_owned());
    }
    if let Some(raised) = &f.raises {
        lines.push(format!("Raises `{}` when it fails; `pcall` catches it.", ty(raised)));
    }
    let text = lines.join("\n\n");
    (!text.is_empty()).then_some(text)
}

fn doc(out: &mut String, text: Option<&str>, indent: &str) {
    for line in text.into_iter().flat_map(str::lines) {
        let _ =
            if line.is_empty() { writeln!(out, "{indent}---") } else { writeln!(out, "{indent}--- {line}") };
    }
}

fn function_type(params: &[Param], r: &Returns, self_ty: Option<&str>) -> String {
    let mut all: Vec<String> = self_ty.map(|s| format!("self: {s}")).into_iter().collect();
    all.extend(params.iter().map(param));
    format!("({}) -> {}", all.join(", "), unknown_out(&returns(r)))
}

/// A type the runtime hands to the script (a result, a field, a constant), with the IR's
/// `Unknown` (data whose shape is decided at run time) as `unknown`, not `any`: the script must check or cast it before
/// it uses it, so no value a runtime call returns is `any`. What the script hands to the runtime stays `any`.
fn unknown_out(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        out.push_str(if word == "any" { "unknown" } else { word });
        word.clear();
    };
    for c in t.chars() {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

fn param(p: &Param) -> String {
    let t = callback(&p.ty).unwrap_or_else(|| ty(&p.ty));
    if p.variadic {
        return format!("...{t}");
    }
    let optional = matches!(p.ty, Ty::Optional { .. } | Ty::Nil | Ty::Unknown { .. });
    if p.optional && !optional {
        let t = if matches!(p.ty, Ty::Union { .. } | Ty::Function { .. }) { format!("({t})") } else { t };
        format!("{}: {t}?", p.name)
    } else {
        format!("{}: {t}", p.name)
    }
}

/// A callback the script passes whose result the runtime takes as it is (`Live<T>`, unknown to the IR) returns
/// whatever the script likes, nothing included: `...any`, which a function returning nothing or several values
/// satisfies (a single `any` would refuse one that returns nothing).
fn callback(t: &Ty) -> Option<String> {
    match t {
        Ty::Function { params, returns } if matches!(**returns, Returns::One { ty: Ty::Unknown { .. } }) => {
            let params: Vec<String> = params.iter().map(param).collect();
            Some(format!("({}) -> ...any", params.join(", ")))
        }
        _ => None,
    }
}

fn key(name: &str) -> String {
    if is_identifier(name) && !KEYWORDS.contains(&name) {
        name.to_owned()
    } else {
        // the names are Rust identifiers or plain words: Rust's escaping of them is Luau's
        format!("[{name:?}]")
    }
}

fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Whether `text` has the identifier `name` as a whole word.
fn mentions(text: &str, name: &str) -> bool {
    words(text).any(|(_, word)| word == name || word.strip_suffix("Statics") == Some(name))
}

/// The identifiers of `text`, each with where it starts.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let bytes = text.as_bytes();
    let mut i = 0;
    std::iter::from_fn(move || {
        while i < bytes.len() {
            let c = bytes[i];
            if c.is_ascii_alphabetic() || c == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                return Some((start, &text[start..i]));
            }
            if c.is_ascii_digit() {
                // a number's digits and letters (`0x1f`) are not an identifier
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                continue;
            }
            i += 1;
        }
        None
    })
}

/// `text` with every identifier in `names` replaced.
fn renamed(text: &str, names: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (start, word) in words(text) {
        if let Some(new) = names.get(word) {
            out.push_str(&text[last..start]);
            out.push_str(new);
            last = start + word.len();
        }
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;

    /// Where the tree is committed.
    fn committed() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("types")
    }

    /// Every file under `dir`, as its `/`-separated path relative to `dir`.
    fn files_under(dir: &Path) -> Vec<String> {
        let mut found = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(folder) = stack.pop() {
            for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if let Ok(relative) = path.strip_prefix(dir) {
                    let parts: Vec<_> =
                        relative.components().map(|c| c.as_os_str().to_string_lossy()).collect();
                    found.push(parts.join("/"));
                }
            }
        }
        found.sort();
        found
    }

    /// The committed tree is what the modules' source generates: a module whose API changed and whose definitions
    /// were not regenerated fails here. `NEOC_REGENERATE=1` writes the tree instead.
    #[test]
    fn the_committed_types_are_what_the_source_generates() {
        let generated = tree();
        let dir = committed();
        if std::env::var_os("NEOC_REGENERATE").is_some_and(|v| !v.is_empty()) {
            if dir.exists() {
                std::fs::remove_dir_all(&dir).expect("the old tree is removed");
            }
            for (path, text) in &generated {
                let file = dir.join(path);
                std::fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
                std::fs::write(&file, text).expect("the file is written");
            }
            return;
        }
        let regenerate = "regenerate with NEOC_REGENERATE=1 cargo test -p neoc-types --lib, and commit it";
        let paths: Vec<String> = generated.iter().map(|(path, _)| path.clone()).collect();
        assert_eq!(
            files_under(&dir),
            paths,
            "tooling/neoc-types/types holds other files than the source generates: {regenerate}"
        );
        for (path, text) in &generated {
            let committed = std::fs::read_to_string(dir.join(path)).unwrap_or_default();
            // a checkout on Windows may end its lines with `\r\n`
            assert!(
                committed.replace("\r\n", "\n") == *text,
                "tooling/neoc-types/types/{path} is not what the source generates: {regenerate}"
            );
        }
    }

    /// No runtime call returns `any`: data whose shape is decided at run time is `unknown`, which the script must
    /// check or cast. `any` is left only where the script hands a value to the runtime (an argument, and the extra
    /// arguments and results of a callback it passes), and in the stub that types each module's table.
    #[test]
    fn no_runtime_call_returns_any() {
        fn words(text: &str) -> Vec<&str> {
            text.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).collect()
        }
        for (path, text) in tree().iter().filter(|(path, _)| {
            std::path::Path::new(path).extension().is_some_and(|ext| ext == "luau") && path != GLOBALS
        }) {
            // the code, without comments, string literals (`"any"` is a glob entry type) and the table stub
            let lines: Vec<String> = text
                .lines()
                .filter(|line| !line.trim_start().starts_with("--"))
                .map(|line| {
                    let mut kept = String::new();
                    for (i, part) in line.replace("} = nil :: any", "}").split('"').enumerate() {
                        if i % 2 == 0 {
                            kept.push_str(part);
                        }
                    }
                    kept
                })
                .collect();
            // what the script is handed: what follows the last `) -> ` of a signature, or a field's type
            let handed: Vec<&str> = lines
                .iter()
                .filter(|line| !line.trim_start().starts_with("export type"))
                .map(|line| match line.strip_prefix("function ").and_then(|_| results_at(line)) {
                    // Lute's `function name(parameters): results`
                    Some(at) => &line[at..],
                    None => line.rsplit_once(") -> ").map_or(line.as_str(), |(_, results)| results),
                })
                .collect();
            let aliases_with_any: Vec<&str> = lines
                .iter()
                .filter_map(|line| line.trim_start().strip_prefix("export type "))
                .filter_map(|rest| rest.split_once(" = "))
                .filter(|(_, body)| words(body).contains(&"any"))
                .map(|(name, _)| name.trim())
                .collect();
            for part in &handed {
                let found = words(part);
                assert!(
                    !found.contains(&"any") || part.contains("...any"),
                    "{path}: a runtime result or field is any: {part}"
                );
                for alias in &aliases_with_any {
                    assert!(
                        !found.contains(alias),
                        "{path}: {alias}, which holds any, is handed to the script: {part}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_neoc_module_has_its_own_file_and_lutes_and_the_globals_are_there() {
        let files = tree();
        let has = |path: &str| files.iter().any(|(p, _)| p == path);
        let modules = neoc_vm::declarations::schema().modules;
        assert!(modules.len() > 40);
        for module in &modules {
            let name = module.name.strip_prefix("@neoc/").expect("a @neoc module");
            assert!(has(&format!("neoc/{name}.luau")), "{name} has a file");
        }
        for path in ["lute/fs.luau", "lute/net/init.luau", "lute/LICENSE", "globals.d.luau"] {
            assert!(has(path), "{path}");
        }
        let text = |path: &str| files.iter().find(|(p, _)| p == path).map_or_default(|(_, t)| t.as_str());
        assert!(
            text("lute/fs.luau").contains("function fs.exists(path: string): boolean"),
            "as Lute ships it"
        );
        assert!(text("lute/LICENSE").contains("MIT"), "Lute's licence notice goes with its definitions");
    }

    #[test]
    fn a_module_exports_short_names_and_reaches_another_modules_types_through_require() {
        let files = tree();
        let fs = &files.iter().find(|(p, _)| p == "neoc/fs.luau").expect("fs").1;
        assert!(fs.starts_with("--!strict\n"), "{fs}");
        assert!(fs.contains("local fs: {") && fs.trim_end().ends_with("return fs"), "{fs}");
        assert!(!fs.contains("neoc_fs_"), "no qualified name is left: {fs}");
        assert!(!fs.contains("declare "), "a module file declares nothing global: {fs}");
        let watcher = files
            .iter()
            .find(|(p, _)| p == "neoc/fs.luau")
            .map(|(_, t)| t.contains("export type Watcher = {"));
        assert_eq!(watcher, Some(true), "an object is a table type: {fs}");
        let imports = files.iter().filter(|(_, t)| t.contains("= require(\"./")).count();
        assert!(imports > 0, "some module uses another's types");
    }

    #[test]
    fn identifiers_are_renamed_whole_and_numbers_are_left_alone() {
        let names = BTreeMap::from([("neoc_a_B".to_owned(), "B".to_owned())]);
        assert_eq!(
            renamed("x: neoc_a_B, y: neoc_a_Bc, z: 0xneoc_a_B", &names),
            "x: B, y: neoc_a_Bc, z: 0xneoc_a_B"
        );
        assert_eq!(key("end"), "[\"end\"]");
        assert_eq!(key("ok"), "ok");
    }

    #[test]
    fn a_passed_on_callback_returns_anything_and_a_getter_only_field_is_read_only() {
        let files = tree();
        let file = |path: &str| &files.iter().find(|(p, _)| p == path).expect(path).1;
        assert!(file("neoc/task.luau").contains("spawn: (body: (...any) -> ...any, ...any) -> Task,"));
        assert!(file("neoc/url.luau").contains("\tread scheme: string,"));
    }
}
