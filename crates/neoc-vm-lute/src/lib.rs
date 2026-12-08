//! Lute's own Luau library, embedded unchanged: `@std/*` is `lute/std/libs` and `@batteries/*` is `batteries` of the
//! [Lute](https://github.com/luau-lang/lute) release pinned by the `lute` submodule (decision 028 of neoc's
//! requirements). Nothing here is edited: a difference from Lute is fixed in neoc's native layer, or reported upstream.
//!
//! Lute's MIT licence notice is `lute/LICENSE`, shipped with neoc.

use rust_embed::Embed;

/// `lute/std/libs` of the pinned release.
#[derive(Embed)]
#[folder = "lute/lute/std/libs/"]
#[include = "*.luau"]
struct Std;

/// `batteries` of the pinned release.
#[derive(Embed)]
#[folder = "lute/batteries/"]
#[include = "*.luau"]
struct Batteries;

/// `definitions` of the pinned release: the luau-lsp type definitions of Lute's native modules (`@lute/<m>` is
/// `<m>.luau`, or `<m>/init.luau`), which neoc's `@lute/*` implement.
#[derive(Embed)]
#[folder = "lute/definitions/"]
#[include = "*.luau"]
struct Definitions;

/// The aliases this library answers to, as `require("@std/json")` names them.
pub const MOUNTS: &[&str] = &["std", "batteries"];

/// The Lute release the embedded library comes from.
pub const RELEASE: &str = "v1.0.0";

/// Lute's licence notice.
pub const LICENSE: &str = include_str!("../lute/LICENSE");

/// The text of `path` (relative, `/`-separated, with its extension) under `mount`, or `None` when there is no such file.
#[must_use]
pub fn file(mount: &str, path: &str) -> Option<String> {
    let bytes = match mount {
        "std" => Std::get(path)?.data,
        "batteries" => Batteries::get(path)?.data,
        _ => return None,
    };
    String::from_utf8(bytes.into_owned()).ok()
}

/// Lute's type definitions of its native modules, each as its path under `definitions` (`/`-separated, such as
/// `fs.luau` or `net/init.luau`) and its text, in path order.
#[must_use]
pub fn definitions() -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = Definitions::iter()
        .filter_map(|path| {
            let text = String::from_utf8(Definitions::get(&path)?.data.into_owned()).ok()?;
            // a checkout on Windows may end the submodule's lines with `\r\n`: the set is the same on every host
            Some((path.into_owned(), text.replace("\r\n", "\n")))
        })
        .collect();
    files.sort();
    files
}

/// Whether `path` (relative, `/`-separated, empty for the mount's root) is a folder of `mount`.
#[must_use]
pub fn is_dir(mount: &str, path: &str) -> bool {
    let prefix = if path.is_empty() { String::new() } else { format!("{path}/") };
    let mut files: Box<dyn Iterator<Item = std::borrow::Cow<'static, str>>> = match mount {
        "std" => Box::new(Std::iter()),
        "batteries" => Box::new(Batteries::iter()),
        _ => return false,
    };
    files.any(|name| name.starts_with(&prefix))
}

#[cfg(test)]
mod tests {
    use super::{definitions, file, is_dir};

    #[test]
    fn the_definitions_are_lutes_own_one_file_per_native_module() {
        let files = definitions();
        let names: Vec<&str> = files.iter().map(|(path, _)| path.as_str()).collect();
        for module in ["fs.luau", "process.luau", "net/init.luau", "time.luau"] {
            assert!(names.contains(&module), "{module} is embedded: {names:?}");
        }
        let fs = &files.iter().find(|(path, _)| path == "fs.luau").expect("fs").1;
        assert!(fs.contains("function fs.exists(path: string): boolean"), "as Lute ships it");
    }

    #[test]
    fn the_json_library_is_lutes_own() {
        let json = file("std", "json.luau").unwrap_or_default();
        assert!(json.contains("-- @std/json"), "json.luau is embedded as Lute ships it");
    }

    #[test]
    fn folders_are_found_and_files_are_not_folders() {
        assert!(is_dir("std", ""));
        assert!(is_dir("std", "test"));
        assert!(!is_dir("std", "json.luau"));
        assert!(is_dir("batteries", "collections"));
        assert!(file("std", "missing.luau").is_none());
        assert!(file("elsewhere", "json.luau").is_none());
        assert!(!is_dir("elsewhere", ""), "a mount that does not exist has no folders");
        assert!(file("batteries", "base64.luau").is_some_and(|text| !text.is_empty()));
        assert!(file("batteries", "missing.luau").is_none());
    }
}
