local semver = require("@neoc/semver")

local text = "worker release v10.20.3-rc.4+build.42 for linux"
local expected = "10.20.3-rc.4"
local range = ">=10.20.3-rc.1, <11.0.0"

assert(semver.coerce("no version here") == nil)
assert(tostring(semver.coerce("release v2.5-01")) == "2.5.0")
local _, invalid = semver.satisfies("1.0.0", "<<bad>>")
assert(invalid.kind == "invalid_range" and invalid.text == "<<bad>>")

return {
    { "coerce-release-text", function() return tostring(assert(semver.coerce(text))) end, expected },
    { "satisfies-prerelease-range", function() return semver.satisfies(expected, range) end, true },
}
