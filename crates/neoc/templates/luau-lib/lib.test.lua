local t = require("lib:test")
local lib = require("{{module}}")

t.describe("{{module}}", function()
    t.test("greets", function()
        t.expect(lib.greet("neoc")):toBe("hello, neoc")
    end)
end)
