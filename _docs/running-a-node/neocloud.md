# Starting a local NeoCloud node

`neocloud serve --data-dir ./node-data` starts the node and its private PostgreSQL server. Run the command again with the same directory to reopen your deployed apps and their data. The first boot installs the PostgreSQL binaries in the shared cache and initializes the cluster under `node-data/postgres`.

If startup fails, the error identifies database setup, server startup or opening the application database. Correct the reported cause and rerun the same command. A server-start error names PostgreSQL’s `start.log`. A new cluster appears at its permanent path only after initialization succeeds. Keep the data directory and its saved password for the retry. [First-boot timeout and recovery](log/2026-12-10-embedded-postgres-first-start.md)
