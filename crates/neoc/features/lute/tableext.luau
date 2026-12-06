local tableext = require("@std/tableext")

local keys = tableext.keys({ a = 1, b = 2, c = 3 })
table.sort(keys)
print(table.concat(keys, ","))
local doubled = tableext.map({ 1, 2, 3 }, function(n)
	return n * 2
end)
print(table.concat(doubled, ","))
print(tableext.any({ 1, 2, 3 }, function(n)
	return n > 2
end), tableext.all({ 1, 2, 3 }, function(n)
	return n > 2
end))
print(table.concat(tableext.reverse({ 1, 2, 3 }), ","))
