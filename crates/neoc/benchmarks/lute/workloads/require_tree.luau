-- Requiring a tree of 50 small modules by path (`./tree/root` requires five group modules, each of which requires
-- nine leaves): one require of the root per process, so the timed call is the whole first load. The harness writes
-- the tree (fixtures.py) next to this script.
local bench = require("./bench")

local options = bench.options()
assert(options.iters == 1 and options.warm == 0, "a module loads once per process")

bench.run(options, function()
	return require("./tree/root")
end, function(tree)
	return string.format("%d modules, total %d", tree.count, tree.total())
end)
