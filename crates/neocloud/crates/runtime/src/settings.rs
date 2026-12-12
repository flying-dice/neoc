//! What the runtime and the services above it need to know about this node: the part of the node's configuration
//! that isn't a choice of adapter, and isn't the API's or the catalog's (the binary reads flags and the environment, and picks the adapters).

use neocloud_domain::app;
use std::{collections::BTreeMap, path::PathBuf, time::Duration};

#[derive(Clone, Debug)]
pub struct Settings {
    pub node: String,
    pub app_domain: String,
    /// Local, content-addressed cache of bundles.
    pub bundle_cache: PathBuf,
    /// VMs per loaded app on this node.
    pub pool_size: usize,
    pub idle_evict: Duration,
    /// How often the active revisions are re-read, in case a deploy announcement was missed.
    pub poll: Duration,
    pub call_budget: Duration,
    pub vm_memory_bytes: usize,
    /// The namespaces served on listeners of their own (`--namespace-listen`), each by the port it is bound to.
    pub namespace_listen: BTreeMap<String, u16>,
}

impl Settings {
    /// Where a deploy's new revision of `app` (qualified) can be opened. An app in the default namespace has its host
    /// name, `<revision>.<app>.<domain>`. A host name holds only a bare name, so an app in a namespace has the same host
    /// name on its namespace's listener, by the port that listener is bound to (`http://<revision>.<app>.<domain>:<port>/`:
    /// never the bind address, which may be a wildcard), or, when the namespace has none, the path
    /// `/apps/<namespace>~<app>@<revision>/` of the main listener.
    pub fn preview(&self, app: &str, revision: &str) -> String {
        let namespace = app::namespace_of(app);
        if namespace.is_empty() {
            return format!("http://{revision}.{app}.{}/", self.app_domain);
        }
        match self.namespace_listen.get(namespace) {
            Some(port) => format!("http://{revision}.{}.{}:{port}/", app::bare(app), self.app_domain),
            None => format!("/apps/{app}@{revision}/"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(namespace_listen: &[(&str, u16)]) -> Settings {
        Settings {
            node: "n".into(),
            app_domain: "example.test".into(),
            bundle_cache: PathBuf::new(),
            pool_size: 1,
            idle_evict: Duration::ZERO,
            poll: Duration::ZERO,
            call_budget: Duration::ZERO,
            vm_memory_bytes: 0,
            namespace_listen: namespace_listen.iter().map(|(n, port)| ((*n).to_owned(), *port)).collect(),
        }
    }

    #[test]
    fn a_preview_reaches_the_qualified_revision() {
        let with = settings(&[("dev", 8081)]);
        assert_eq!(with.preview("notes", "abc"), "http://abc.notes.example.test/");
        // the bound port, on the namespace's listener, which routes host names to `dev`'s apps
        assert_eq!(with.preview("dev~notes", "abc"), "http://abc.notes.example.test:8081/");
        // no listener for `qa`: the main listener's path, never the default app's host name
        assert_eq!(with.preview("qa~notes", "abc"), "/apps/qa~notes@abc/");
        assert_eq!(settings(&[]).preview("dev~notes", "abc"), "/apps/dev~notes@abc/");
    }
}
