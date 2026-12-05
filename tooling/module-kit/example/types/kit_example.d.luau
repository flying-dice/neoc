-- require("kit_example"): the neoc module kit's example module.
declare kit_example: {
    -- A list of integers as a compact JSON array: encode_ints({1, 2}) == "[1,2]".
    encode_ints: (list: { number }) -> string,
}
return kit_example
