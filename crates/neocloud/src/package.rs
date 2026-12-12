//! Packaging what `neocloud deploy` and `neocloud dev` are given as a deployment body.

use crate::terminal::paint;
use anyhow::bail;
use neoc_package::{Package, hidden};
use neocloud_domain::bundle::{AppFiles, valid_app, wanted};
use serde_json::{Map, Value};
use std::path::Path;

/// An app as a deployment body: a directory, a `.zip`, a `.tar.gz` or a bundle file, read by `neoc-package` as the node
/// reads them. Its Luau modules and `public/` files, plus the manifest's settings, and the name the app gives itself;
/// that name is checked only when `named` (the caller names no app of its own).
pub fn read_app(path: &Path, named: bool) -> anyhow::Result<(String, Map<String, Value>)> {
    let package =
        Package::open(path, &wanted).map_err(|error| anyhow::anyhow!("{}: {error}", path.display()))?;
    let app =
        AppFiles::from_package(package).map_err(|error| anyhow::anyhow!("{}: {error}", path.display()))?;
    for path in &app.skipped {
        eprintln!("{} skipped {path}: only text files can be deployed", paint("33", "!"));
    }
    let name = match app.app {
        Some(name) => name,
        None => default_name(path)?,
    };
    if named && !valid_app(&name) {
        bail!(
            "`{name}` can't be an app name: set \"app\" in neocloud.json (lowercase letters, digits, inner hyphens)"
        );
    }
    Ok((name, app.body))
}

/// Whether `path` is named like a sealed app: `<name>-<version>-<target>.app.ntar`, compressed or not.
pub fn is_ntar(path: &Path) -> bool {
    path.is_file()
        && path.file_name().is_some_and(|name| {
            neoc_package::ntar::Kind::of(&name.to_string_lossy()) == Some(neoc_package::ntar::Kind::App)
        })
}

/// The sealed app at `path`, read and checked (limits, canonical form, label, hashes, native libraries): its bytes as they
/// go to the node, and the name its label gives. The node admits it again for itself (its target, ABI and modules).
pub fn read_ntar(path: &Path) -> anyhow::Result<(Vec<u8>, String)> {
    let shown = |error: &dyn std::fmt::Display| anyhow::anyhow!("{}: {error}", path.display());
    let bytes = std::fs::read(path).map_err(|e| shown(&e))?;
    let app = neoc_package::ntar::App::from_bytes(&bytes).map_err(|e| shown(&e))?;
    Ok((bytes, app.label().name.clone()))
}

/// The name an app gets when its manifest names none: the directory's, or the file's without its extension.
fn default_name(path: &Path) -> anyhow::Result<String> {
    let file = path.canonicalize()?;
    let name = file.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    Ok(neoc_package::package_stem(&name).to_lowercase())
}

/// Whether a changed `path` under the app directory `dir` could belong in its bundle (nothing hidden).
pub fn is_app_file(dir: &Path, path: &Path) -> bool {
    path.strip_prefix(dir).is_ok_and(|relative| !hidden(&relative.to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_named_without_its_extension() {
        let dir = std::env::temp_dir().join("neocloud-package-test");
        std::fs::create_dir_all(&dir).unwrap();
        for (file, name) in
            [("Notes.tar.gz", "notes"), ("hello.zip", "hello"), ("App.luau", "app"), ("plain", "plain")]
        {
            std::fs::write(dir.join(file), "x").unwrap();
            assert_eq!(default_name(&dir.join(file)).unwrap(), name);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
