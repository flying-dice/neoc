local t = require("@neoc/test")
local greet = require("greet")

t.describe("greet", function()
    t.test("names who it greets", function()
        t.expect(greet("neoc")):toBe("hello from neoc")
    end)
end)
