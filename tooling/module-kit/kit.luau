--!nonstrict
-- The neoc module kit's logic, as a table of functions (what test_neoc_kit.py loaded as a module): `neoc-kit.luau` is
-- the program, and the tests call these functions directly, putting stand-ins in their place on the table.

local K = {}

require("./parts/base")(K)
require("./parts/pins")(K)
require("./parts/dry")(K)
require("./parts/names")(K)
require("./parts/build")(K)
require("./parts/bench")(K)
require("./parts/cli")(K)

return K
