--!strict
-- Story numbers refer to the order of top-level list items in the acceptance section.
return function(text: string): { string }
	local criteria: { string } = {}
	local inSection = false
	for line in string.gmatch(text .. "\n", "([^\n]*)\n") do
		if string.match(line, "^## Acceptance criteria%s*$") then
			inSection = true
		elseif inSection then
			if string.match(line, "^## ") or string.match(line, "^%*%*Status today") then
				break
			end
			local item = string.match(line, "^%- (.+)") or string.match(line, "^%d+%. (.+)")
			if item then
				table.insert(criteria, (string.gsub(item, "%s+$", "")))
			elseif #criteria > 0 then
				local continuation = string.match(line, "^  +(%S.-)%s*$")
				if continuation then
					criteria[#criteria] ..= " " .. continuation
				end
			end
		end
	end
	return criteria
end
