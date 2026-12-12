//! `NeoCloud`'s domain: pure types and rules with no I/O and no dependency on any other `NeoCloud` crate.
//!
//! - [`app`]: an app's identity, its namespace and qualified name, and the SQL roles it gets.
//! - [`apis`]: the modules apps are offered, and the zero-trust rules for declaring and granting them.
//! - [`bundle`]: the app format (`neocloud.json` and its files), validation, revisions, resources and bindings.
//! - [`resource`]: canonical URIs, allowlist matching and provider permission.
//! - [`bindings`]: historical named bindings retained for stored revisions.
//! - [`cron`]: five-field cron schedules.
//! - [`ntar`]: admitting a sealed `.app.ntar` to a node, and what a revision records of it.
//! - [`percent`]: percent-encoding and form decoding.
//! - [`sealed`]: secrets at rest (ChaCha20-Poly1305 under the cluster key).
//! - [`token`]: hex, random tokens, digests and the constant-time token comparison.

pub mod apis;
pub mod app;
pub mod bindings;
pub mod bundle;
pub mod cron;
pub mod ntar;
pub mod percent;
pub mod resource;
pub mod sealed;
pub mod token;
