//! `require("@kit_example")` gives `{ encode_ints = function(list) }`: a list of integers as a JSON array, the one
//! thing the kit's smoke test benches against OpenResty's cjson. It is written as every module repository writes
//! its API: an mlua-ir module, from which the declarations are generated, and `neoc_module::module!`.

use neoc_module::{mlua, mlua_ir};

/// The neoc module kit's example module.
#[mlua_ir::module("kit_example")]
mod api {
    use super::mlua;

    /// A list of integers as a compact JSON array. Anything else in the list raises.
    ///
    /// ```luau
    /// assert(kit_example.encode_ints({ 1, 2, 3 }) == "[1,2,3]")
    /// assert(kit_example.encode_ints({}) == "[]")
    /// ```
    pub fn encode_ints(list: Vec<i64>) -> mlua::Result<String> {
        let mut out = String::with_capacity(2 + list.len() * 4);
        out.push('[');
        for (i, n) in list.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&n.to_string());
        }
        out.push(']');
        Ok(out)
    }
}

neoc_module::module!(kit_example, api);

// Unit tests beside the code, not counted by the coverage gates; they embed Luau, so the module feature is off.
#[cfg(all(test, not(feature = "module")))]
#[path = "lib_tests.rs"]
mod tests;
