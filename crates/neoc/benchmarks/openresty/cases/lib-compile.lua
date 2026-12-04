local lfs = require("lfs")
local pipe = require("ngx.pipe")
local root = os.tmpname()
assert(os.remove(root))
assert(lfs.mkdir(root))
local entrypoint, output = root .. "/main.lua", root .. "/main"
local source = assert(io.open(entrypoint, "wb"))
assert(source:write('print("compiled:" .. (6 * 7))\n'))
assert(source:close())

local function spawn(command)
    local child = assert(pipe.spawn(command, { merge_stderr = true }))
    local stdout = assert(child:stdout_read_all())
    local success, reason, code = child:wait()
    assert(success and reason == "exit" and code == 0, stdout)
    return stdout
end

local function build()
    spawn({ "/bin/sh", "-c", [[cd "$1" && exec luajit /opt/neoc-bench/luastatic.lua \
        main.lua /opt/neoc-bench/libluajit.a -I/usr/local/openresty/luajit/include/luajit-2.1]], "benchmark", root })
    return true
end

local function verify()
    assert(spawn({ output }) == "compiled:42\n")
end

build()
verify()
return {
    { "package-standalone-script", function() return build() end, true },
}, function()
    local ok, reason = pcall(verify)
    assert(os.remove(output))
    assert(os.remove(output .. ".luastatic.c"))
    assert(os.remove(entrypoint))
    assert(lfs.rmdir(root))
    assert(ok, reason)
end
