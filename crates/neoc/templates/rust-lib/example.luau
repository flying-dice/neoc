-- `@{{module}}` is cargo's own output, named in .luaurc: `cargo build --release` is the only build step
local m = require("@{{module}}")

print(m.greet("world"), m.version)
