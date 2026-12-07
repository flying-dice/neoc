local semver = require("@neoc/semver")
local before, after = "10.20.3-rc.4", "10.20.3-rc.10"
return {
    { "compare-numeric-prerelease-labels", function()
        local old = assert(semver.Version.parse(before))
        local new = assert(semver.Version.parse(after))
        return old:compare(new) == "less"
    end, true },
}
