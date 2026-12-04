local book = { catalogue = { products = { { versions = { { number = 42 } } } } } }
local path = { "catalogue", "products", 1, "versions", 1, "number" }
return {
    { "nested-path-scalar", function()
        local value = book
        for _, step in ipairs(path) do value = value[step] end
        return value
    end, 42 },
}
