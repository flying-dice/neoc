//! kit_example's unit tests, with Luau embedded (`cargo llvm-cov --no-default-features --lib`).

use super::*;

fn encode(lua: &Lua, list: &str) -> LuaResult<String> {
    let exports = kit_example(lua)?;
    let encode: LuaFunction = exports.get("encode_ints")?;
    encode.call(lua.load(list).eval::<LuaTable>()?)
}

#[test]
fn encodes_a_list_as_a_json_array() {
    let lua = Lua::new();
    assert_eq!(encode(&lua, "{1, 2, 3}").unwrap(), "[1,2,3]");
    assert_eq!(encode(&lua, "{}").unwrap(), "[]");
}

#[test]
fn refuses_what_is_not_an_integer() {
    let lua = Lua::new();
    assert!(encode(&lua, "{1, 'two'}").is_err());
}

#[test]
fn declares_the_abi_it_was_built_for() {
    // SAFETY: neoc_module_abi returns a static NUL-terminated string
    let abi = unsafe { std::ffi::CStr::from_ptr(neoc_module_abi()) };
    assert_eq!(abi.to_str().unwrap(), neoc_module::ABI);
}
