--!nocheck
-- The spec files of the neoc suite, in run order. Each entry loads lazily (`--file` runs one without the others);
-- spec/run.luau stops when a test_*.luau file is missing here.
return {
	{ "test_001_run_with_only_allowed_modules", function()
		return require("./test_001_run_with_only_allowed_modules")
	end },
	{ "test_002_decide_at_a_permission_prompt", function()
		return require("./test_002_decide_at_a_permission_prompt")
	end },
	{ "test_003_grant_modules_with_flags", function()
		return require("./test_003_grant_modules_with_flags")
	end },
	{ "test_004_refuse_clearly_without_a_terminal", function()
		return require("./test_004_refuse_clearly_without_a_terminal")
	end },
	{ "test_005_remember_allowed_modules_in_config", function()
		return require("./test_005_remember_allowed_modules_in_config")
	end },
	{ "test_006_remember_answers_for_archives", function()
		return require("./test_006_remember_answers_for_archives")
	end },
	{ "test_007_run_a_package", function()
		return require("./test_007_run_a_package")
	end },
	{ "test_009_control_where_modules_are_found", function()
		return require("./test_009_control_where_modules_are_found")
	end },
	{ "test_010_use_a_native_module", function()
		return require("./test_010_use_a_native_module")
	end },
	{ "test_011_refuse_a_native_module_built_for_another_neoc", function()
		return require("./test_011_refuse_a_native_module_built_for_another_neoc")
	end },
	{ "test_012_start_a_project", function()
		return require("./test_012_start_a_project")
	end },
	{ "test_013_build_a_native_module_with_cargo", function()
		return require("./test_013_build_a_native_module_with_cargo")
	end },
	{ "test_014_ship_an_app_as_one_bundle_file", function()
		return require("./test_014_ship_an_app_as_one_bundle_file")
	end },
	{ "test_015_compile_an_app_to_one_executable", function()
		return require("./test_015_compile_an_app_to_one_executable")
	end },
	{ "test_016_run_a_compiled_executable_safely", function()
		return require("./test_016_run_a_compiled_executable_safely")
	end },
	{ "test_017_understand_a_failure", function()
		return require("./test_017_understand_a_failure")
	end },
	{ "test_018_use_built_in_modules", function()
		return require("./test_018_use_built_in_modules")
	end },
	{ "test_019_embed_the_runtime", function()
		return require("./test_019_embed_the_runtime")
	end },
	{ "test_020_run_an_inline_snippet", function()
		return require("./test_020_run_an_inline_snippet")
	end },
	{ "test_022_run_many_scripts_and_globs", function()
		return require("./test_022_run_many_scripts_and_globs")
	end },
	{ "test_023_run_tests", function()
		return require("./test_023_run_tests")
	end },
	{ "test_024_rely_on_exit_status", function()
		return require("./test_024_rely_on_exit_status")
	end },
	{ "test_024_trace_capture", function()
		return require("./test_024_trace_capture")
	end },
	{ "test_025_workers_inherit_permissions", function()
		return require("./test_025_workers_inherit_permissions")
	end },
	{ "test_026_run_scripts_as_plain_luau_text", function()
		return require("./test_026_run_scripts_as_plain_luau_text")
	end },
	{ "test_027_know_where_neoc_keeps_its_files", function()
		return require("./test_027_know_where_neoc_keeps_its_files")
	end },
	{ "test_032_every_runtime_api_is_typed", function()
		return require("./test_032_every_runtime_api_is_typed")
	end },
	{ "test_038_install_a_published_package", function()
		return require("./test_038_install_a_published_package")
	end },
	{ "test_examples", function()
		return require("./test_examples")
	end },
}
