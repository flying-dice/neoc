# process.run cannot kill a child or close its stdin, and a script cannot write to stderr

- **What:** in Lute v1.0.0, `@lute/process`'s `run` gives no process id and no way to kill a child, and cannot close a child's stdin; a script has no way to write to stderr.
- **neoc:** no difference to record; these are limits of Lute the repository tooling works around. The Luau scoreboard (`scripts/lute-tests.luau`) tags each run with a unique token and stops a run past its timeout by command line (`pkill -f`, or `Stop-Process` on Windows), gives each child a stdin pipe nothing writes to, and writes its few stderr lines through a child shell.
- **Found:** porting the scoreboard to Luau (local PR 13), 2026-12-07.
