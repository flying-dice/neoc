--!nocheck
-- Story 019: Exercise the public Rust embedding API.

local embedding = require("../harness/embedding")

local STORY = { "neoc", "019" }

return function(spec)
	-- An embedder chooses which built-in modules `package.preload` offers.
	spec.test("embedder chooses builtin modules", { story = STORY, ac = 1 }, function(t)
		embedding.check(t, "embedder_chooses_builtin_modules")
	end)

	-- An embedder supplies a policy that is asked for the module name and the call site as a module is about to load, and
	-- for a native library as it is about to open, and that either permits or gives a reason for refusing.
	spec.test("embedder supplies a policy", { story = STORY, ac = 2 }, function(t)
		embedding.check(t, "embedder_supplies_policy")
	end)

	-- An embedder supplies where Luau files are read from (the file system, memory, or its own); `./` in `package.path` is
	-- that source's root.
	spec.test("embedder supplies where luau files are read from", { story = STORY, ac = 3 }, function(t)
		embedding.check(t, "embedder_supplies_module_source")
	end)

	-- With no source supplied, no Luau file is read.
	spec.test("with no source no luau file is read", { story = STORY, ac = 4 }, function(t)
		embedding.check(t, "no_source_reads_no_files")
	end)

	-- Native code loads only when the embedder supplies a native loader.
	spec.test("native code loads only with a native loader", { story = STORY, ac = 5 }, function(t)
		embedding.check(t, "native_code_needs_a_loader")
	end)

	-- An embedder that carries its own configuration can supply the value `LUA_PATH` would give, and the templates of its own native libraries.
	spec.test("embedder can supply lua path values", { story = STORY, ac = 6 }, function(t)
		embedding.check(t, "embedder_supplies_search_paths")
	end)

	-- A worker the script starts is built with the same choices as the script.
	spec.test("a worker is built with the same choices", { story = STORY, ac = 7 }, function(t)
		embedding.check(t, "worker_inherits_embedding_choices")
	end)
end
