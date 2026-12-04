local counts = { active = 0 }
local count = 0
return {
    { "replace-scalar-map-value", function()
        count = 1 - count
        counts.active = count
        return counts.active == count
    end, true },
}
