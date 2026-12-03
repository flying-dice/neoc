//! `NeoCloud`'s runtime service: the apps loaded on this node ([`Runtime`]: lazy loading, VM pools, hot swap, previews,
//! idle eviction), deploy and rollback, and the background workers every node runs ([`workers`]). It depends on the
//! ports and the platform store, never on a concrete adapter, and knows nothing of HTTP or the catalog.

mod bundle_cache;
mod deploy;
mod runtime;
mod settings;
pub mod workers;

pub use deploy::{DeployBody, GRANTORS, DeployError, Rollback, check_bindings, deploy_bundle, deploy_with, missing_native, rollback_revision};
pub use bundle_cache::BundleOrigin;
pub use runtime::{Loaded, Runtime, short};
pub use settings::Settings;
