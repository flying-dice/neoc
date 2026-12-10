//! Commit verified package directories and configuration under a project-local installer lock.
use super::Resolution;
use crate::{manifest, ntar::json_settings};
use serde_json::{Value, json};
use std::{
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
};

const LOOM: &str = "loom.config.luau";
const ALIASES: &str = ".luaurc";

pub(super) fn optional_file(path: &Path) -> Result<Option<String>, String> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Ok(m) if m.is_file() && m.len() <= manifest::MAX_SOURCE as u64 => fs::read_to_string(path)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display())),
        Ok(_) => Err(format!(
            "{}: expected a regular file of at most 256 KiB",
            path.display()
        )),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn loom(old: Option<&str>, root: &Path, r: &Resolution) -> Result<String, String> {
    let project = root
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| super::component(s).is_ok())
        .unwrap_or("app");
    let name = &r.root;
    let rev = &r.source.rev;
    let url = format!("https://github.com/{}", r.source.repo);
    let spec = format!("{{ rev = \"{rev}\", source = \"{url}\", sourceKind = \"github\" }}");
    let build = format!(
        "{{ runtime = \"{}\", entry = \"main.luau\" }}",
        env!("CARGO_PKG_VERSION")
    );
    let Some(original) = old else {
        return Ok(format!(
            "return {{\n    package = {{\n        name = \"{project}\",\n        version = \"0.1.0\",\n        dependencies = {{ [\"{name}\"] = {spec} }},\n    }},\n    neoc = {build},\n}}\n"
        ));
    };
    let data = manifest::evaluate(original, LOOM)?;
    let pkg = data["package"]
        .as_object()
        .ok_or("loom.config.luau: expected a package table")?;
    let mut additions = Vec::new();
    if let Some(deps) = pkg.get("dependencies") {
        let deps = deps
            .as_object()
            .ok_or("package.dependencies must be a table")?;
        if let Some(existing) = deps.get(name) {
            if !existing["source"]
                .as_str()
                .and_then(super::source::repository_from_url)
                .is_some_and(|repo| repo.eq_ignore_ascii_case(&r.source.repo))
                || existing["rev"] != rev.as_str()
                || existing["sourceKind"] != "github"
                || existing.get("name").is_some_and(|n| n != name)
            {
                return Err(format!(
                    "package.dependencies.{name} already names another dependency"
                ));
            }
        } else {
            additions.push(format!("project.package.dependencies[\"{name}\"] = {spec}"));
        }
    } else {
        additions.push(format!(
            "project.package.dependencies = {{ [\"{name}\"] = {spec} }}"
        ));
    }
    if data.get("neoc").is_none() {
        additions.push(format!("project.neoc = {build}"));
    }
    if additions.is_empty() {
        return Ok(original.to_owned());
    }
    // Preserve the author's original Luau, including locals, comments, other keys and computed fields.
    let updated = format!(
        "local project = (function()\n{}\nend)()\n{}\nreturn project\n",
        original.trim_end(),
        additions.join("\n")
    );
    manifest::evaluate(&updated, LOOM)?;
    Ok(updated)
}

/// Read only the runtime's Luau settings; unrelated config tables may hold functions.
pub(crate) fn luau_settings(source: &str, file: &str) -> Result<Value, String> {
    manifest::evaluate(
        &format!("local config = (function()\n{source}\nend)()\nreturn config.luau or {{}}"),
        file,
    )
}

fn aliases(file: &str, old: Option<&str>, r: &Resolution) -> Result<String, String> {
    let original = old.unwrap_or("{}");
    let (mut rc, luau) = match json_settings(file, original)? {
        Some(json) => (json, false),
        None => (luau_settings(original, file)?, true),
    };
    let map = rc
        .as_object_mut()
        .ok_or(".luaurc must be an object")?
        .entry("aliases")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or(".luaurc aliases must be an object")?;
    let mut additions = Vec::new();
    for (name, path) in &r.aliases {
        if let Some((_, existing)) = map.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)) {
            if existing != path {
                return Err(format!(
                    ".luaurc: alias '{name}' already points elsewhere; choose its path before installing"
                ));
            }
        } else {
            map.insert(name.clone(), Value::String(path.clone()));
            additions.push(format!("config.luau.aliases[\"{name}\"] = \"{path}\""));
        }
    }
    if additions.is_empty()
        && let Some(old) = old
    {
        return Ok(old.to_owned());
    }
    if luau {
        let updated = format!(
            "local function copy(source)\n    local result = {{}}\n    for key, value in source or {{}} do result[key] = value end\n    return result\nend\nlocal config = copy((function()\n{original}\nend)())\nconfig.luau = copy(config.luau)\nconfig.luau.aliases = copy(config.luau.aliases)\n{}\nreturn config\n",
            additions.join("\n")
        );
        luau_settings(&updated, file)?;
        return Ok(updated);
    }
    let pretty = format!("{rc:#}\n");
    if pretty.len() <= manifest::MAX_SOURCE {
        return Ok(pretty);
    }
    // A densely written configuration can fit on input but exceed the same limit when indented.
    let compact = rc.to_string();
    if compact.len() > manifest::MAX_SOURCE {
        return Err(format!(
            "{file}: adding package aliases would exceed {} KiB",
            manifest::MAX_SOURCE / 1024
        ));
    }
    Ok(compact)
}

/// Check paths without following a link in an already-installed tree. A retry can reuse byte-identical files.
fn same_folder(staged: &Path, installed: &Path) -> io::Result<bool> {
    if !fs::symlink_metadata(installed)?.is_dir() {
        return Ok(false);
    }
    let staged_entries = fs::read_dir(staged)?.collect::<io::Result<Vec<_>>>()?;
    // Loom extracts development dotfiles too. They are outside our package projection,
    // except for the two module configuration files whose contents change resolution.
    let mut visible = 0;
    for entry in fs::read_dir(installed)? {
        let name = entry?.file_name();
        let name = name.to_string_lossy();
        if !neoc_package::hidden(&name) || matches!(name.as_ref(), ".luaurc" | ".config.luau") {
            visible += 1;
        }
    }
    if staged_entries.len() != visible {
        return Ok(false);
    }
    for entry in staged_entries {
        let dst = installed.join(entry.file_name());
        let meta = match fs::symlink_metadata(&dst) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            result => result?,
        };
        let matches = if entry.file_type()?.is_dir() {
            meta.is_dir() && same_folder(&entry.path(), &dst)?
        } else {
            meta.is_file()
                && meta.len() == entry.metadata()?.len()
                && fs::read(entry.path())? == fs::read(dst)?
        };
        if !matches {
            return Ok(false);
        }
    }
    Ok(true)
}

fn lock(root: &Path) -> Result<File, String> {
    let path = root.join(".neoc-install.lock");
    if fs::symlink_metadata(&path).is_ok_and(|m| !m.is_file()) {
        return Err("expected a regular .neoc-install.lock".into());
    }
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    lock.lock()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(lock)
}

pub(super) fn commit(
    root: &Path,
    staging: &mut tempfile::TempDir,
    r: &Resolution,
) -> Result<(), String> {
    let stage = staging.path();
    let _lock = lock(root)?;
    let packages = root.join("Packages");
    if fs::symlink_metadata(&packages).is_ok_and(|m| !m.is_dir()) {
        return Err("Packages must be a project-local directory".into());
    }
    let old_loom = optional_file(&root.join(LOOM))?;
    let (file, old_rc) = match optional_file(&root.join(ALIASES))? {
        Some(rc) => (ALIASES, Some(rc)),
        None => match optional_file(&root.join(".config.luau"))? {
            Some(config) => (".config.luau", Some(config)),
            None => (ALIASES, None),
        },
    };
    let updates = [
        (LOOM, loom(old_loom.as_deref(), root, r)?, old_loom),
        (file, aliases(file, old_rc.as_deref(), r)?, old_rc),
    ];
    let mut moves = Vec::new();
    for folder in &r.folders {
        let dest = packages.join(folder);
        let from = stage.join(folder);
        match fs::symlink_metadata(&dest) {
            Ok(_)
                if same_folder(&from, &dest).map_err(|e| format!("{}: {e}", dest.display()))? => {}
            Ok(_) => {
                return Err(format!(
                    "Packages/{folder} already exists with different contents"
                ));
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => moves.push((from, dest, None)),
            Err(e) => return Err(format!("{}: {e}", dest.display())),
        }
    }
    for (file, text, old) in updates {
        if old.as_deref() == Some(&text) {
            continue;
        }
        let new = stage.join(file);
        fs::write(&new, text).map_err(|e| format!("writing the updated {file}: {e}"))?;
        let backup = if let Some(old) = old {
            let backup = stage.join(format!("{file}.original"));
            fs::write(&backup, old).map_err(|e| format!("backing up {file}: {e}"))?;
            Some(backup)
        } else {
            None
        };
        moves.push((new, root.join(file), backup));
    }
    let created_packages = match fs::create_dir(&packages) {
        Ok(()) => true,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => false,
        Err(e) => return Err(format!("{}: {e}", packages.display())),
    };
    let mut committed: Vec<(PathBuf, PathBuf, Option<PathBuf>)> = Vec::new();
    for (from, to, backup) in moves {
        if let Err(e) = fs::rename(&from, &to) {
            let mut errors = vec![format!("{}: {e}", to.display())];
            for (from, to, backup) in committed.into_iter().rev() {
                let restored = match backup {
                    Some(old) => fs::rename(old, &to),
                    None => fs::rename(&to, from),
                };
                if let Err(undo) = restored {
                    errors.push(format!("restoring {}: {undo}", to.display()));
                }
            }
            if created_packages && let Err(undo) = fs::remove_dir(&packages) {
                errors.push(format!("removing {}: {undo}", packages.display()));
            }
            if errors.len() > 1 {
                // The caller may still need an original settings file that failed to move back.
                staging.disable_cleanup(true);
                errors.push(format!(
                    "recovery files retained in {}",
                    staging.path().display()
                ));
            }
            return Err(errors.join("; "));
        }
        committed.push((from, to, backup));
    }
    Ok(())
}
