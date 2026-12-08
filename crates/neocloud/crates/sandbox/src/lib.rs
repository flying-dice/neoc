//! `NeoCloud`'s app sandbox: one Luau VM per app revision on the neoc runtime ([`Vm`]), offered only the modules
//! `neocloud_domain::apis::OFFERED` catalogs: neoc's and the `neocloud:*` platform modules ([`modules`]), which reach the ports through
//! [`Platform`]. Pools of VMs, hot swap and the node's workers are the runtime service's (`neocloud-runtime`).

pub mod modules;
pub mod cache;
pub mod native;
pub mod ntar;
mod resources;
mod vm;

pub use resources::{ResourceHost, ResourceResult, Resources};
pub use vm::{CallError, HttpRequest, Platform, Response, Vm, route_print, sandboxed_engine, within_budget};
