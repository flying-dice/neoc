//! `NeoCloud`'s runtime service: the apps loaded on this node ([`Runtime`]: lazy loading, VM pools, hot swap, previews,
//! idle eviction), deploy and rollback, and the background workers every node runs ([`workers`]). It depends on the
//! ports and the platform store, never on a concrete adapter, and knows nothing of HTTP or the catalog.

mod bundle_cache;
mod deploy;
mod ntar;
mod resources;
mod runtime;
mod settings;
pub mod workers;

pub use bundle_cache::BundleOrigin;
pub use deploy::{
    DeployBody, DeployError, Deployed, GRANTORS, Rollback, deploy_bundle, deploy_with, grantor,
    missing_native, rollback_revision,
};
pub use ntar::{NtarDeploy, admit_ntar, deploy_ntar, native_refusal};
pub use runtime::{Loaded, Runtime, short};
pub use settings::{NamespaceListener, Settings};
