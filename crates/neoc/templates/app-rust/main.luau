-- cargo's own output first: `cargo build --release --manifest-path rust/Cargo.toml` is the only build step
package.cpath = "./{{crate_dir}}target/release/lib?.dylib;./{{crate_dir}}target/release/lib?.so;" .. package.cpath

local m = require("{{module}}")

print(m.greet("{{name}}"), m.version)
