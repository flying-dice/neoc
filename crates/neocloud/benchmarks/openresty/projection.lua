local rapidjson = require("rapidjson")

return function(body)
    -- RapidJSON's input stream uses NUL as its end marker.
    assert(not body:find("\0", 1, true), "JSON contains a raw NUL byte")
    local document = rapidjson.Document()
    assert(document:parse(body))
    local id = assert(document:get("/id"), "JSON is missing /id")
    local state = assert(document:get("/state"), "JSON is missing /state")
    return id .. ":" .. state
end
