//! Paths inside an `.app.ntar`: confined to the archive, and unpackable on every host.

use crate::{MAX_ENTRIES, MAX_PATH};
use std::collections::{BTreeMap, BTreeSet};

/// The longest one name in a path.
const MAX_NAME: usize = 255;
/// Characters Windows refuses in a file name (a control character is refused everywhere).
const WINDOWS_REFUSED: &[char] = &['<', '>', ':', '"', '|', '?', '*'];
/// Device names Windows reserves, with or without an extension.
const DEVICES: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9",
    "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// `raw` as a path inside the archive: `\` is `/`, a leading `./`, empty and `.` parts are dropped, so `.\lib//a.luau`
/// is `lib/a.luau`.
///
/// # Errors
/// The path is empty, absolute (`/x`, `C:x`), holds a `..` part, a NUL or control character, a character or name
/// Windows cannot hold (`:`, `*`, `CON`, a trailing dot or space), a name over 255 bytes, or is over
/// [`MAX_PATH`] long.
pub fn clean(raw: &str) -> Result<String, String> {
    let shown = || raw.chars().take(40).collect::<String>();
    let slashed = raw.replace('\\', "/");
    if slashed.starts_with('/') {
        return Err(format!("{}: an absolute path", shown()));
    }
    let mut parts = Vec::new();
    for part in slashed.split('/').filter(|part| !part.is_empty() && *part != ".") {
        if part == ".." {
            return Err(format!("{}: a path outside the app (..)", shown()));
        }
        name_problem(part).map_or(Ok(()), |why| Err(format!("{}: {why}", shown())))?;
        parts.push(part);
    }
    if parts.is_empty() {
        return Err("an empty path".to_owned());
    }
    let path = parts.join("/");
    if path.len() > MAX_PATH {
        return Err(format!("{}…: a path over {MAX_PATH} characters", shown()));
    }
    Ok(path)
}

fn name_problem(name: &str) -> Option<String> {
    if name.len() > MAX_NAME {
        return Some(format!("a name over {MAX_NAME} bytes"));
    }
    if let Some(bad) = name.chars().find(|c| c.is_control() || WINDOWS_REFUSED.contains(c)) {
        return Some(format!("{bad:?} cannot be in a file name on every host"));
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Some("a name ending in a dot or a space cannot be unpacked on Windows".to_owned());
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_lowercase();
    DEVICES.contains(&stem.as_str()).then(|| "a device name reserved on Windows".to_owned())
}

/// Whether `paths` (already clean) can all be unpacked side by side: not too many, no two that differ only in case, none
/// that is both a file and a folder.
///
/// # Errors
/// The first path that conflicts, named.
pub fn conflicts<'a>(paths: impl IntoIterator<Item = &'a str>) -> Result<(), String> {
    let paths: Vec<&str> = paths.into_iter().collect();
    if paths.len() > MAX_ENTRIES {
        return Err(format!("the app holds more than {MAX_ENTRIES} entries"));
    }
    let mut lower = BTreeSet::new();
    for path in &paths {
        if !lower.insert(path.to_lowercase()) {
            return Err(format!("{path}: differs only in case from another file"));
        }
    }
    // a file and a folder of one name, in any case: `Lib` and `lib/a` cannot both be unpacked on a case-insensitive disk
    for path in &paths {
        for (at, _) in path.match_indices('/') {
            if lower.contains(&path[..at].to_lowercase()) {
                return Err(format!("{}: is both a file and a folder", &path[..at]));
            }
        }
    }
    // a folder spelt two ways: `LIB/a.luau` and `lib/b.luau` cannot both keep their exact paths on such a disk either
    let mut folders: BTreeMap<String, &str> = BTreeMap::new();
    for path in &paths {
        for (at, _) in path.match_indices('/') {
            let folder = &path[..at];
            if let Some(first) = folders.insert(folder.to_lowercase(), folder)
                && first != folder
            {
                return Err(format!("{first} and {folder}: folders that differ only in case"));
            }
        }
    }
    Ok(())
}
