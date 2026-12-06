//! Unit benches: instructions per call of encode_ints, counted by callgrind (gungraun), with Luau embedded. The neoc
//! module kit runs them (`kit units`, and `-- --save-baseline=NAME` / `-- --baseline=NAME` to compare). The list is
//! bench/bench.lua's; the setup that builds it is not counted.

use std::hint::black_box;

use gungraun::prelude::*;
use neoc_module::mlua::prelude::*;

fn encoding(length: i64) -> (Lua, LuaFunction, LuaTable) {
    let lua = neoc_module::testing::lua();
    let exports = kit_example::kit_example(&lua).unwrap();
    let list = lua.create_sequence_from(1..=length).unwrap();
    (lua, exports.get("encode_ints").unwrap(), list)
}

#[library_benchmark]
#[bench::thousand(args = (1000), setup = encoding)]
fn encode_ints((lua, encode, list): (Lua, LuaFunction, LuaTable)) -> (Lua, LuaValue) {
    let json: LuaValue = black_box(&encode).call(black_box(list)).unwrap();
    (lua, json)
}

library_benchmark_group!(name = units, benchmarks = [encode_ints]);
main!(library_benchmark_groups = units);
