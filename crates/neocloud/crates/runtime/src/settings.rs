//! What the runtime and the services above it need to know about this node: the part of the node's configuration
//! that isn't a choice of adapter, and isn't the API's or the catalog's (the binary reads flags and the environment, and picks the adapters).

use std::{path::PathBuf, time::Duration};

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
}
