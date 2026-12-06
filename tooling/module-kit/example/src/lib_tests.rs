//! kit_example's unit tests, with Luau embedded (`cargo test --no-default-features --lib`). `neoc_module::module!`
//! adds the declarations and doc-example tests.

use neoc_module::mlua::prelude::*;

fn encode(lua: &Lua, list: &str) -> LuaResult<String> {
    let exports = crate::kit_example(lua)?;
    let encode: LuaFunction = exports.get("encode_ints")?;
    encode.call(lua.load(list).eval::<LuaTable>()?)
}

#[test]
fn encodes_a_list_as_a_json_array() {
    let lua = neoc_module::testing::lua();
    assert_eq!(encode(&lua, "{1, 2, 3}").unwrap(), "[1,2,3]");
    assert_eq!(encode(&lua, "{-7}").unwrap(), "[-7]");
    assert_eq!(encode(&lua, "{}").unwrap(), "[]");
}

#[test]
fn refuses_what_is_not_an_integer() {
    let lua = neoc_module::testing::lua();
    assert!(encode(&lua, "{1, 'two'}").is_err());
}
