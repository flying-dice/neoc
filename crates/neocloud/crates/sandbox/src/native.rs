//! Native modules on a node: none, until an app carries its own in its `.app.ntar`
//! ([NEOC-768](https://flying-dice.atlassian.net/browse/NEOC-768), decision 041 of neoc's requirements).
//!
//! A node used to offer the libraries its operator installed where the node's `LUA_CPATH` named. That discovery is
//! retired ([NEOC-728](https://flying-dice.atlassian.net/browse/NEOC-728), breaking): a node reads no `LUA_CPATH`,
//! offers no native module, and an app VM has no native loader at all, so neither a node's environment nor anything an
//! app does (a `package.cpath` of its own, an alias or a path in its bundle) loads a library. A node started with
//! `LUA_CPATH` set says once, as it starts, that the variable is no longer read. An app that declares a native module
//! (a bare name in `apis`) is refused at deploy and at load, saying why ([`NativeModules::missing`]); one that carries a
//! library in its archive is refused at deploy, as before.
//!
//! The type stays as the seam the `.app.ntar` fills: the heartbeat and the console still read which native modules a
//! node offers, and today that is none.

/// Why no native module loads on a node, for the refusals that name one.
pub const NOT_YET: &str = "NeoCloud loads no native module until an app carries its own in its .app.ntar (NEOC-768): \
                           a node no longer installs native modules from its LUA_CPATH (NEOC-728)";

/// The native modules a node offers: none (see the module's documentation).
#[derive(Debug, Default)]
pub struct NativeModules;

impl NativeModules {
    /// What this node offers: nothing, whatever its environment says. A `LUA_CPATH` in it is reported once, since an
    /// operator who set it expects modules that will not load.
    pub fn from_env() -> Self {
        Self::reading(std::env::var_os("LUA_CPATH").is_some())
    }

    /// What a node whose environment does (`lua_cpath_set`) or does not set `LUA_CPATH` offers: nothing either way.
    pub fn reading(lua_cpath_set: bool) -> Self {
        if lua_cpath_set {
            tracing::warn!(
                "LUA_CPATH is set but no longer read: {NOT_YET}; unset it, and grant no native module until then"
            );
        }
        Self
    }

    /// The names of the native modules offered here, as the heartbeat and the console list them: none.
    pub fn names(&self) -> Vec<String> {
        Vec::new()
    }

    /// The native modules among `modules` (bare names) that can't load here: every one.
    pub fn missing<'a>(&self, modules: impl IntoIterator<Item = &'a String>) -> Vec<&'a String> {
        modules.into_iter().filter(|m| neocloud_domain::apis::kind(m) == "native").collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A node whose `LUA_CPATH` is set offers no native module, the same as one whose is not: every native module an
    /// app names is missing, and built-in ones never are.
    #[test]
    fn a_nodes_lua_cpath_offers_no_native_module() {
        for set in [true, false] {
            let native = NativeModules::reading(set);
            assert!(native.names().is_empty());
            let modules = ["hello_native".to_owned(), "@neoc/json".to_owned(), "neocloud:kv".to_owned()];
            assert_eq!(native.missing(&modules), [&modules[0]]);
        }
    }
}
