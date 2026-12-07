local t = require("@neoc/test")
local greet = require("greet")

t.describe("greet", function()
    t.test("greets and slugs", function()
        t.expect(greet("Hello World")):toBe('hello from Hello World: hello-world (2 words, "Hello World")')
    end)
end)
