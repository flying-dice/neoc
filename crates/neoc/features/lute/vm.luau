local vm = require("@lute/vm")

local child = vm.create("./vm-child")
local copy = child.echo({ name = "list", items = { 1, 2, 3 } })
print(copy.name, #copy.items, copy.items[3])
print(child.counter(), child.counter(), child.counter())
print(child.where())
