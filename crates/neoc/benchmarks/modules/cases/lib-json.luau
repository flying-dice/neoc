local json = require("@neoc/json")

local book = json.object()
book:set("catalogue", { products = { { versions = { { number = 42 } } } } })
local path = { "catalogue", "products", 1, "versions", 1, "number" }
local catalogue = book:get("catalogue")
local array = json.array()
array:push("current")
local _, bad_index = pcall(array.get, array, 0)
assert(json.error_of(bad_index).kind == "zero_index")
assert(book:at({ "catalogue", "products", 2 }) == nil)
book:set("blank", nil)
assert(book:has("blank") and book:kind("blank") == "null")

return {
    { "nested-path-scalar", function() return book:at(path) end, 42 },
    { "live-container-to-table", function() return catalogue:to_table().products[1].versions[1].number end, 42 },
}
