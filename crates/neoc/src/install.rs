//! Resolve packages into a temporary directory before exposing any dependency or changing project configuration.
#[cfg(test)]
mod tests;

mod project;
mod source;
pub(crate) use project::luau_settings;

use clap::Args;
use neoc_package::{
    MAX_ENTRIES, MAX_FILES,
    ntar::{Target, path},
};
use source::{Github, Source};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    path::Path,
};

type Files = BTreeMap<String, Vec<u8>>;

#[derive(Debug, Args)]
pub struct Install {
    /// Public GitHub owner/repository[@version], `FlipbookBatteries` or hyper.
    name: String,
    /// Platform for native assets (defaults to this machine).
    #[arg(long)]
    target: Option<String>,
}

fn component(value: &str) -> Result<(), String> {
    let mut bytes = value.bytes();
    if !bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_')
        || !bytes.all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        || path::clean(value).is_err()
        || value.len() > 128
    {
        return Err(format!(
            "invalid repository, package name or revision '{value}'"
        ));
    }
    Ok(())
}

fn store(dir: &Path, files: &Files) -> Result<(), String> {
    path::conflicts(files.keys().map(String::as_str))?;
    for (file, bytes) in files {
        let clean = path::clean(file)?;
        if clean != *file {
            return Err(format!("{file}: invalid package path"));
        }
        let to = dir.join(clean);
        fs::create_dir_all(to.parent().ok_or("missing package directory")?)
            .and_then(|()| fs::write(&to, bytes))
            .map_err(|e| format!("{}: {e}", to.display()))?;
    }
    Ok(())
}

struct Resolution {
    root: String,
    source: Source,
    folders: Vec<String>,
    aliases: BTreeMap<String, String>,
}

impl Resolution {
    fn resolve(
        dir: &Path,
        project: &Path,
        first: source::Download,
        mut download: impl FnMut(&source::Child) -> Result<source::Download, String>,
    ) -> Result<Self, String> {
        let mut resolved = Self {
            root: first.name.clone(),
            source: first.source.clone(),
            folders: Vec::new(),
            aliases: BTreeMap::new(),
        };
        let mut fetched = BTreeMap::new();
        let mut directories = BTreeSet::new();
        let mut pending = VecDeque::new();
        if let Some(text) = project::optional_file(&project.join("loom.config.luau"))? {
            for dependency in source::project_dependencies(&text)? {
                // Keep existing Loom installations, including their local changes.
                let folder = format!("{}@{}", dependency.name, dependency.source.rev);
                if !project.join("Packages").join(folder).is_dir() {
                    pending.push_back(dependency);
                }
            }
        }
        let mut size = 0usize;
        let mut entries = 0usize;
        let mut next = Some((first.name.clone(), first));
        while let Some((alias, d)) = next.take() {
            let folder = format!("{}@{}", d.name, d.source.rev);
            let location = format!("./Packages/{folder}{}", d.entry);
            if !directories.insert(folder.to_ascii_lowercase()) {
                return Err(format!("multiple sources would install {folder}"));
            }
            add_alias(&mut resolved.aliases, &alias, &location)?;
            entries = entries.saturating_add(d.files.len());
            size = size.saturating_add(d.files.values().map(Vec::len).sum::<usize>());
            if entries > MAX_ENTRIES || size > MAX_FILES || resolved.folders.len() >= 128 {
                return Err("the dependency graph exceeds the package limits".into());
            }
            store(&dir.join(&folder), &d.files)?;
            fetched.insert(d.source.package_key(&d.name), location);
            resolved.folders.push(folder);
            pending.extend(d.children);
            while let Some(child) = pending.pop_front() {
                let key = child.source.package_key(&child.name);
                if let Some(location) = fetched.get(&key) {
                    add_alias(&mut resolved.aliases, &child.alias, location)?;
                    continue;
                }
                let package = download(&child)?;
                next = Some((child.alias, package));
                break;
            }
        }
        Ok(resolved)
    }
}

fn add_alias(
    aliases: &mut BTreeMap<String, String>,
    name: &str,
    location: &str,
) -> Result<(), String> {
    let key = name.to_ascii_lowercase();
    // These mounts already resolve to runtime libraries. The package's files remain reachable by path.
    if ["lute", "std", "neoc", "neocloud", "self"].contains(&key.as_str()) {
        return Ok(());
    }
    if aliases
        .iter()
        .any(|(alias, to)| alias.eq_ignore_ascii_case(name) && to != location)
    {
        return Err(format!("alias '{name}' refers to two different packages"));
    }
    aliases.insert(name.to_owned(), location.to_owned());
    Ok(())
}

pub fn run(args: &Install) -> Result<String, String> {
    let target = match &args.target {
        Some(t) => Target::parse(t).ok_or_else(|| format!("unknown target '{t}'"))?,
        None => Target::current().ok_or("unsupported install target")?,
    };
    let root = std::env::current_dir()
        .map_err(|e| format!("locating the current project directory: {e}"))?;
    let mut staging = tempfile::Builder::new()
        .prefix(".neoc-install-")
        .tempdir_in(&root)
        .map_err(|e| format!("creating install staging in {}: {e}", root.display()))?;
    let (repo, rev) = source::requested(&args.name)?;
    let github = Github::new()?;
    let first = github.download(&repo, rev.as_deref(), None, target)?;
    let result = Resolution::resolve(staging.path(), &root, first, |child| {
        github.download(
            &child.source.repo,
            Some(&child.source.rev),
            Some(&child.name),
            target,
        )
    })?;
    project::commit(&root, &mut staging, &result)?;
    let name = if result.aliases.contains_key(&result.root) {
        format!("@{}", result.root)
    } else {
        format!("./Packages/{}@{}", result.root, result.source.rev)
    };
    Ok(format!(
        "{}@{} as {name}",
        result.source.repo, result.source.rev
    ))
}
