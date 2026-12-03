--!strict
local text_utils = require("text_utils") -- found through package.path: LUA_PATH="../text_utils/?.luau;;", see README.md

return function(name: string): string
    return `hello from {name}: {text_utils.slugify(name)} ({text_utils.word_count(name)} words, "{text_utils.truncate(name, 12)}")`
end
