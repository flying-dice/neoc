//! The one check before an app runs, the same in `neoc run` and on a `NeoCloud` node.

use super::{App, Label, Refusal, Target, canonical};
use std::collections::BTreeSet;

/// A runtime and the built-in modules it provides: exactly the modules it names, or every module under some prefixes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provider {
    /// What messages call it: `neoc`, `neocloud`.
    pub name: String,
    /// The module-name prefixes it provides, whatever the module (a stand-in for an inventory: `@neoc/typo` is
    /// "provided" by a prefix). Used only when [`modules`](Self::modules) is `None`.
    pub families: Vec<String>,
    /// The exact modules it provides (`@neoc/fs`, `@lute/crypto`), as the runtime's own catalog lists them. When set, a
    /// module not in it is refused, nonexistent ones included, whatever the prefixes.
    pub modules: Option<BTreeSet<String>>,
}

impl Provider {
    /// A runtime that provides exactly `modules`: pass its canonical catalog (`neoc_vm::modules::names()`, the
    /// `@lute/` names it links, the platform modules a node offers) so that only what exists is admitted.
    #[must_use]
    pub fn exact(name: &str, modules: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            name: name.to_owned(),
            families: Vec::new(),
            modules: Some(modules.into_iter().map(|module| canonical(&module.into())).collect()),
        }
    }

    /// A runtime that provides every module under `families` (`@neoc/`): only which runtime a family belongs to.
    #[must_use]
    pub fn prefixes(name: &str, families: &[&str]) -> Self {
        Self {
            name: name.to_owned(),
            families: families.iter().map(|family| (*family).to_owned()).collect(),
            modules: None,
        }
    }

    /// Whether this runtime provides `module`, named as the runtime resolves it (an alias in any case).
    #[must_use]
    pub fn provides(&self, module: &str) -> bool {
        let module = canonical(module);
        match &self.modules {
            Some(modules) => modules.contains(&module),
            None => self.families.iter().any(|family| module.starts_with(family.as_str())),
        }
    }
}

/// Every runtime that provides built-in modules, so a message can say which one does when this one does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    /// The runtimes.
    pub providers: Vec<Provider>,
}

impl Catalog {
    /// `neoc`: `@neoc/*`, `@lute/*`, `@std/*`; `neocloud`: those and `@neocloud/*`, all by prefix.
    ///
    /// Prefixes admit a module that does not exist (`@neoc/typo`) and one a runtime does not offer (`@lute/process` on
    /// `NeoCloud`): they only say which runtime a family belongs to. A caller that has the runtimes' own catalogs builds an
    /// [`exact`](Self::exact) one and runs [`Host::with_catalog`].
    #[must_use]
    pub fn standard() -> Self {
        let neoc = ["@neoc/", "@lute/", "@std/"];
        let cloud: Vec<&str> = neoc.iter().copied().chain(["@neocloud/"]).collect();
        Self { providers: vec![Provider::prefixes("neoc", &neoc), Provider::prefixes("neocloud", &cloud)] }
    }

    /// A catalog of runtimes' own inventories: each provider decides what it provides (see [`Provider::exact`]).
    #[must_use]
    pub fn exact(providers: Vec<Provider>) -> Self {
        Self { providers }
    }
}

/// A machine that starts apps: what it is, and so which apps it refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Host {
    /// The platform it runs on.
    pub target: Target,
    /// Its `NeoC` release.
    pub runtime: String,
    /// Its native ABI.
    pub abi: String,
    /// The runtime it is, by name in the [`Catalog`].
    pub provider: String,
    /// Every runtime, to say which provides a module this one does not.
    pub catalog: Catalog,
}

impl Host {
    /// `neoc run` on `target`, release `runtime` with native ABI `abi`, admitting built-ins by prefix; see
    /// [`Catalog::standard`] and [`with_catalog`](Self::with_catalog).
    #[must_use]
    pub fn neoc(target: Target, runtime: &str, abi: &str) -> Self {
        Self::of("neoc", target, runtime, abi)
    }

    /// A `NeoCloud` node on `target`.
    #[must_use]
    pub fn neocloud(target: Target, runtime: &str, abi: &str) -> Self {
        Self::of("neocloud", target, runtime, abi)
    }

    /// A host that is the runtime called `provider` in `catalog`, built from the runtimes' own inventories: it refuses a
    /// built-in module the runtime does not list before any of the app runs. This is the constructor to use;
    /// [`neoc`](Self::neoc) and [`neocloud`](Self::neocloud) know only prefixes.
    #[must_use]
    pub fn with_catalog(provider: &str, target: Target, runtime: &str, abi: &str, catalog: Catalog) -> Self {
        Self {
            target,
            runtime: runtime.to_owned(),
            abi: abi.to_owned(),
            provider: provider.to_owned(),
            catalog,
        }
    }

    fn of(provider: &str, target: Target, runtime: &str, abi: &str) -> Self {
        Self::with_catalog(provider, target, runtime, abi, Catalog::standard())
    }

    /// Whether the app described by `label` may run here; the label of an [`App`] has been checked against its files already.
    /// All the reasons are given, not only the first: the target, the ABI, and each built-in module this runtime does not
    /// provide.
    ///
    /// # Errors
    /// The [`Refusal`], in plain words.
    pub fn admit_label(&self, label: &Label) -> Result<(), Refusal> {
        let mut problems = Vec::new();
        if label.target != self.target {
            problems.push(format!("this is a {} app; this machine is {}", label.target, self.target));
        }
        if label.abi != self.abi {
            problems
                .push(format!("this app needs native ABI '{}'; this runtime is '{}'", label.abi, self.abi));
        }
        let me = self.catalog.providers.iter().find(|provider| provider.name == self.provider);
        for (module, users) in &label.builtins {
            if me.is_some_and(|me| me.provides(module)) {
                continue;
            }
            let only: Vec<&str> = self
                .catalog
                .providers
                .iter()
                .filter(|provider| provider.name != self.provider && provider.provides(module))
                .map(|provider| provider.name.as_str())
                .collect();
            let who =
                if only.is_empty() { "no runtime".to_owned() } else { format!("only {}", only.join(", ")) };
            problems.push(format!(
                "this app needs {module} (used by {}), which {who} provides",
                users.join(", ")
            ));
        }
        Refusal::of(problems)
    }

    /// Whether `app` may run here.
    ///
    /// # Errors
    /// See [`admit_label`](Self::admit_label).
    pub fn admit(&self, app: &App) -> Result<(), Refusal> {
        self.admit_label(app.label())
    }
}

/// What a file name says an archive is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `<name>-<version>-<target>.app.ntar[.gz]`: an app to run.
    App,
    /// `<name>-<version>.lib.ntar[.gz]`: a package to install.
    Lib,
}

impl Kind {
    /// The kind of the archive called `file_name` (any case, any folder), when it is one of the two.
    #[must_use]
    pub fn of(file_name: &str) -> Option<Self> {
        let name = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name).to_ascii_lowercase();
        let name = name.strip_suffix(".gz").unwrap_or(&name);
        if name.ends_with(".app.ntar") {
            Some(Self::App)
        } else if name.ends_with(".lib.ntar") {
            Some(Self::Lib)
        } else {
            None
        }
    }
}

/// `neoc run` takes apps.
///
/// # Errors
/// `hasher-1.0.0.lib.ntar is a package to install, not an app to run`, or the name is neither kind.
pub fn require_app(file_name: &str) -> Result<(), Refusal> {
    match Kind::of(file_name) {
        Some(Kind::App) => Ok(()),
        Some(Kind::Lib) => {
            Refusal::of(vec![format!("{file_name} is a package to install, not an app to run")])
        }
        None => Refusal::of(vec![format!("{file_name} is not an .app.ntar")]),
    }
}

/// Installing takes packages.
///
/// # Errors
/// `hasher-1.0.0-linux_x64.app.ntar is an app to run, not a package to install`.
pub fn require_lib(file_name: &str) -> Result<(), Refusal> {
    match Kind::of(file_name) {
        Some(Kind::Lib) => Ok(()),
        Some(Kind::App) => {
            Refusal::of(vec![format!("{file_name} is an app to run, not a package to install")])
        }
        None => Refusal::of(vec![format!("{file_name} is not a .lib.ntar")]),
    }
}
