-- `@{{module}}` is cargo's own output, named in .luaurc: `cargo build --release --manifest-path rust/Cargo.toml` is the
-- only build step
local m = require("@{{module}}")

print(m.greet("{{name}}"), m.version)
