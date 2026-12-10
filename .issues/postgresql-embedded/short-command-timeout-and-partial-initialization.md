# First initialization can exceed the default command deadline

**What.** In `postgresql_embedded` 0.22.0, the default command timeout is five seconds. `PostgreSQL::setup` recognizes an initialized cluster by the presence of `postgresql.conf`. PostgreSQL writes that file before bootstrapping its catalogs finishes.

**See it.** A real PostgreSQL 19 `initdb` delayed for six seconds exceeded the default. Invoking initdb with `--no-clean -c shared_preload_libraries=missing_first_boot_fixture` left a configuration file on disk after a post-bootstrap failure. [Pinned dependency source](https://docs.rs/postgresql_embedded/0.22.0/src/postgresql_embedded/postgresql.rs.html) · [Regression scenario](../../spec/neocloud/test_001_one_node.luau)

**NeoCloud.** Allow 30 seconds per command, initialize fresh clusters beside their destination and publish them only on success. Existing clusters reopen in place. [Story 001](../../crates/neocloud/requirements/stories/001-run-one-node-with-no-external-services.md)

**Found.** 2026-12-10 on Linux x64 during an Alpha desktop application run with concurrent build load.
