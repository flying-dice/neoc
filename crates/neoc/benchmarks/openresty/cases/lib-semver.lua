local semver = require("semver")
local before, after = "10.20.3-rc.4", "10.20.3-rc.10"
return {
    { "compare-numeric-prerelease-labels", function()
        return semver(before) < semver(after)
    end, true },
}
