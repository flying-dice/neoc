local yaml = require("@neoc/yaml")

local config = { port = 8443, host = "example.local", enabled = true }
local document = "enabled: true\nhost: example.local\nport: 8443\n"
return {
    { "encode-sorted-config", function()
        return assert(yaml.encode(config))
    end, document },
    { "decode-config", function()
        local parsed = assert(yaml.decode_string(document))
        return parsed.enabled == true and parsed.host == "example.local" and parsed.port == 8443
    end, true },
}
