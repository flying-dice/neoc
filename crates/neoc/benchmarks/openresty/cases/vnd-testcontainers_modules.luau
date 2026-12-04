local containers = require("vnd:testcontainers_modules")
local spec = {image="alpine", tag="3.20",
    cmd={"sh","-c","trap 'exit 0' TERM; echo neoc-ready; while :; do sleep 1 & wait $!; done"},
    wait={type="stdout",message="neoc-ready"}}
return {
    { "start-wait-stop-remove", function()
        local child = assert(containers.generic(spec))
        assert(child:stop())
        return true
    end, true },
}
