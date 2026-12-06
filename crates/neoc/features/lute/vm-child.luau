local count = 0

return {
	echo = function(value)
		return value
	end,
	counter = function()
		count += 1
		return count
	end,
	where = function()
		return "in the child VM", count
	end,
}
