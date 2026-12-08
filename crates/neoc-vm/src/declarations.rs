//! The declarations of the modules this crate links, read from the schema mlua-ir builds from their Rust.
//!
//! [`schema`] is the IR every generator reads: [`crate::types`] makes the luau-lsp type definitions from it, one Luau
//! file per module (decision 035), and `declarations::typescript()` is the `.d.ts` `TypeScriptToLua` reads.
//! `cargo run -p neoc-vm --example declarations -- <dir>` writes the schema, the `.d.ts` and the type definitions.

use mlua_ir::ir::Ir;

/// Every module and type, as the IR the generators read.
#[must_use]
pub fn schema() -> Ir {
    // referencing the modules keeps them linked, so their registrations are in the schema
    let _ = crate::modules::names().count();
    mlua_ir::schema(env!("CARGO_PKG_VERSION"))
}

/// The TypeScript declarations.
#[must_use]
pub fn typescript() -> String {
    mlua_ir_gen::ts::file(&schema())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_declarations_describe_the_pilots_with_their_types() {
        let ts = typescript();
        assert!(ts.contains("@neoc/base64") && ts.contains("@neoc/time"), "{ts}");
        // Genuinely unknown data is `any` in Luau (which cannot narrow `unknown`) and `unknown` in TypeScript; so
        // TypeScript shows that nothing else is untyped.
        assert!(
            !ts.contains(": any") && !ts.contains("<any>") && !ts.contains("any[]"),
            "nothing is `any`: {ts}"
        );
    }

    #[test]
    fn every_error_is_a_declared_union_of_kinds() {
        let ir = schema();
        let base64 =
            crate::types::tree().into_iter().find(|(path, _)| path == "neoc/base64.luau").expect("base64").1;
        for kind in ["invalid_byte", "invalid_padding"] {
            assert!(base64.contains(kind), "{kind} is declared:\n{base64}");
        }
        assert!(ir.type_def("neoc_base64_DecodeError").is_some());
    }
}
