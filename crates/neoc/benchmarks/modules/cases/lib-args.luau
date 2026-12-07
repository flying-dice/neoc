local args = require("@neoc/args")
local global = {
    { name = "verbose", short = "v", type = "boolean" },
    { name = "color", type = "boolean" },
}
local flags = {
    { name = "include", short = "I", type = "string", multiple = true },
    { name = "jobs", short = "j", type = "number", default = 4 },
}
for i = 1, 20 do
    flags[#flags + 1] = { name = "setting-" .. i, type = "string", default = "auto" }
end
local config = {
    name = "build-tool",
    flags = global,
    subcommands = {
        build = { description = "Compile sources", flags = flags },
        clean = { description = "Remove output" },
    },
}
local argv = { "-v", "build", "-I", "code", "-I", "vendor", "-j", "8", "main.luau" }
local simple = { name = "say", flags = { { name = "name", type = "string" } } }
local missing, err = args.parse({ "build", "--not-a-flag" }, config)
assert(missing == nil and err ~= nil)
local parsed = assert(args.parse(argv, config))
assert(parsed.flags.verbose and parsed.subcommand.flags.include[2] == "vendor")

return {
    { "parse-subcommand-with-22-options", function()
        local result = assert(args.parse(argv, config))
        return result.subcommand.name == "build" and result.subcommand.flags.jobs == 8
            and result.subcommand.flags["setting-20"] == "auto"
            and result.subcommand.positional[1] == "main.luau"
    end, true },
    { "render-simple-help", function()
        local help = assert(args.help(simple))
        return help:find("--name", 1, true) ~= nil and help:find("say", 1, true) ~= nil
    end, true },
}
