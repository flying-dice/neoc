local http = require("neocloud:http")
local aws = require("aws")

local config = {
    endpoint = "http://localstack:4566",
    region = "us-east-1",
    access_key = "test",
    secret_key = "test",
    timeout = 3,
}
local body = '{"TableName":"bench","Key":{"id":{"S":"one"}}}'

http.on_request(function()
    local response, status, detail = aws.dynamodb_get_item(config, body)
    assert(response, tostring(status) .. " " .. tostring(detail))
    return { value = response:get("Item"):get("value"):get("S") }
end)
