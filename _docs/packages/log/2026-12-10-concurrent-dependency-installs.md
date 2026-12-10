# Concurrent dependency installs

On Linux x64, two clients submitted different sealed revisions for the same configured app using the same base revision. The node activated one revision and reported HTTP 409 to the other client. The app served the winning content, kept its grants and retained only the previously active and winning revisions.

The CLI reads the active revision before it prepares a dependency. Rolling back to that same revision satisfies the condition. After a conflict, reconcile the local source with the winner before retrying. An HTTP client can send the observed revision in `base_revision`, including an empty value for an app awaiting its first deployment. [Executable two-client check](../../../spec/neocloud/test_041_install_by_name.luau) · [Install contract](../../../crates/neocloud/requirements/stories/041-install-by-name.md)
