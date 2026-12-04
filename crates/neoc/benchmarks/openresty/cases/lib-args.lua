local argparse = require("argparse")

local function build()
    local parser = argparse("build-tool"):add_help(false)
    parser:flag("-v --verbose")
    parser:flag("--color")
    local sub = parser:command("build", "Compile sources"):add_help(false)
    sub:option("-I --include"):count("*")
    sub:option("-j --jobs"):convert(tonumber):default("4")
    for i = 1, 20 do
        sub:option("--setting-" .. i):default("auto")
    end
    sub:argument("source")
    parser:command("clean", "Remove output"):add_help(false)
    return parser
end

local argv = { "-v", "build", "-I", "code", "-I", "vendor", "-j", "8", "main.luau" }
return {
    { "parse-subcommand-with-22-options", function()
        local result = build():parse(argv)
        return result.build and result.jobs == 8 and result.setting_20 == "auto" and result.source == "main.luau"
    end, true },
    { "render-simple-help", function()
        local parser = argparse("say"):add_help(false)
        parser:option("--name")
        local help = parser:get_help()
        return help:find("--name", 1, true) ~= nil and help:find("say", 1, true) ~= nil
    end, true },
}
