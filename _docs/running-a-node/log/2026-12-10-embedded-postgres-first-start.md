# A busy first database initialization can outlast five seconds

Two fresh Linux Alpha nodes exited with `deadline has elapsed` five seconds after starting embedded PostgreSQL under build load. In a controlled run, adding six seconds before the real `initdb` reproduced the timeout using a cached PostgreSQL 19 installation. The database had not reached the step that selects its loopback port.

NeoCloud now allows 30 seconds per embedded PostgreSQL command. A fresh cluster is initialized in a temporary directory on the same filesystem and moved into place only on success. In the Linux acceptance check, a real post-bootstrap failure left the permanent cluster path available for a new attempt. The retry completed with a six-second delay using the saved password, and the next restart completed within five seconds. [Executable first-boot and restart checks](../../../spec/neocloud/test_001_one_node.luau) · [Single-node requirements](../../../crates/neocloud/requirements/stories/001-run-one-node-with-no-external-services.md)

A separate Linux check reopened a pre-change cluster with its deployed revision in 0.16 seconds. Killing a disposable node during first setup and restarting it with the same directory and password reached readiness in 1.36 seconds. An abrupt termination can leave a temporary initialization directory behind. The next attempt uses a fresh temporary directory.
