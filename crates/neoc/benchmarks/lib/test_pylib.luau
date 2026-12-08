--!nonstrict
-- scripts/lute.sh run crates/neoc/benchmarks/lib/test_pylib.luau
local pylib = require("./pylib")
local t = require("./unittest")

t.test("JSON null never equals an empty object or an empty array", function()
	t.assertFalse(pylib.equal(pylib.null, {}))
	t.assertFalse(pylib.equal({}, pylib.null))
	t.assertFalse(pylib.equal(pylib.null, pylib.array()))
	t.assertTrue(pylib.equal(pylib.null, pylib.null))
	local decoded = pylib.loads('{"a": null, "b": {}}')
	t.assertFalse(pylib.equal(decoded.a, decoded.b))
	t.assertFalse(pylib.equal(decoded, pylib.loads('{"a": {}, "b": {}}')))
end)

t.test("an empty array is not an empty object", function()
	t.assertFalse(pylib.equal(pylib.loads("[]"), pylib.loads("{}")))
end)

t.test("floats print as Python prints them", function()
	t.assertEqual(pylib.floatRepr(0.1), "0.1")
	t.assertEqual(pylib.floatRepr(12), "12.0")
	t.assertEqual(pylib.floatRepr(1e22), "1e+22")
	t.assertEqual(pylib.dumps({ 1, 2.5 }), "[1, 2.5]")
end)

t.run()
