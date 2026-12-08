-- kit_example's part of the benchmark: encode_ints under neoc, cjson.encode on the same list under LuaJIT.
-- Both give "[1,2,...]", so the kit can compare the results.
local harness = require("harness")
local encode
if jit then
  encode = require("cjson").encode
else
  encode = require("@kit_example").encode_ints
end

local list = {}
for i = 1, 1000 do
  list[i] = i
end

harness.run {
  { name = "encode_ints", fn = encode, input = list },
}
