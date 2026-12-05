local jsonpath = require("jsonpath")
local book = { catalogue = { products = { { versions = { { number = 42 } } } } } }
local path = assert(jsonpath.grammer():match("$.catalogue.products[0].versions[0].number"))
return {
    { "nested-path-scalar", function()
        return jsonpath.value(book, path)
    end, 42 },
}
