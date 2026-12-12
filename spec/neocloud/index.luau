--!nocheck
-- The spec files of the NeoCloud suite, in run order (ui/ stays Python/Playwright and is not listed). Each entry loads lazily
-- (`--file` runs one without the others); spec/run.luau stops when a test_*.luau file is missing here. Entries whose file
-- is not ported yet are skipped by `--file`, and fail the run when everything is loaded.
return {
	{ "test_001_bundled_offline", function()
		return require("./test_001_bundled_offline")
	end },
	{ "test_001_one_node", function()
		return require("./test_001_one_node")
	end },
	{ "test_002_cluster", function()
		return require("./test_002_cluster")
	end },
	{ "test_003_deploy_folder", function()
		return require("./test_003_deploy_folder")
	end },
	{ "test_004_package_forms", function()
		return require("./test_004_package_forms")
	end },
	{ "test_005_hot_deploy", function()
		return require("./test_005_hot_deploy")
	end },
	{ "test_006_preview", function()
		return require("./test_006_preview")
	end },
	{ "test_007_rollback", function()
		return require("./test_007_rollback")
	end },
	{ "test_008_dev", function()
		return require("./test_008_dev")
	end },
	{ "test_009_templates", function()
		return require("./test_009_templates")
	end },
	{ "test_010_split_files", function()
		return require("./test_010_split_files")
	end },
	{ "test_011_zero_trust", function()
		return require("./test_011_zero_trust")
	end },
	{ "test_012_013_modules_pages", function()
		return require("./test_012_013_modules_pages")
	end },
	{ "test_014_native_modules", function()
		return require("./test_014_native_modules")
	end },
	{ "test_015_add_from_releases", function()
		return require("./test_015_add_from_releases")
	end },
	{ "test_016_017_release_sync", function()
		return require("./test_016_017_release_sync")
	end },
	{ "test_018_019_held_and_source", function()
		return require("./test_018_019_held_and_source")
	end },
	{ "test_020_bindings", function()
		return require("./test_020_bindings")
	end },
	{ "test_021_kv", function()
		return require("./test_021_kv")
	end },
	{ "test_022_sql", function()
		return require("./test_022_sql")
	end },
	{ "test_023_queue", function()
		return require("./test_023_queue")
	end },
	{ "test_024_cron", function()
		return require("./test_024_cron")
	end },
	{ "test_025_vars_secrets", function()
		return require("./test_025_vars_secrets")
	end },
	{ "test_026_027_ports", function()
		return require("./test_026_027_ports")
	end },
	{ "test_027_kafka_rewind", function()
		return require("./test_027_kafka_rewind")
	end },
	{ "test_028_logs", function()
		return require("./test_028_logs")
	end },
	{ "test_029_cluster_view", function()
		return require("./test_029_cluster_view")
	end },
	{ "test_030_mcp", function()
		return require("./test_030_mcp")
	end },
	{ "test_031_032_console_api", function()
		return require("./test_031_032_console_api")
	end },
	{ "test_033_limits", function()
		return require("./test_033_limits")
	end },
	{ "test_035_routing", function()
		return require("./test_035_routing")
	end },
	{ "test_036_adapters", function()
		return require("./test_036_adapters")
	end },
	{ "test_037_health_and_auth", function()
		return require("./test_037_health_and_auth")
	end },
	{ "test_038_delete_app", function()
		return require("./test_038_delete_app")
	end },
	{ "test_039_author_and_serve_a_service", function()
		return require("./test_039_author_and_serve_a_service")
	end },
	{ "test_041_install_by_name", function()
		return require("./test_041_install_by_name")
	end },
	{ "test_043_develop_and_publish_an_app", function()
		return require("./test_043_develop_and_publish_an_app")
	end },
	{ "test_045_namespaces", function()
		return require("./test_045_namespaces")
	end },
	{ "test_catalog_forms_and_previews", function()
		return require("./test_catalog_forms_and_previews")
	end },
	{ "test_examples", function()
		return require("./test_examples")
	end },
}
