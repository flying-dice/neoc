---
type: story
importance: "Must have"
---

# Run the released binary on a stock machine

As someone installing neoc, I want the binary for my platform to start with nothing else installed, so that downloading it and checking its sum is all the setup there is, on Windows as on Linux and macOS.

## Acceptance criteria

1. Each `neoc-<target>` release asset starts on a stock machine of its platform, with no compiler runtime or other library installed.
2. The Windows binary imports only DLLs that Windows ships. The release refuses to publish a build that imports any other DLL and names that DLL.
3. A pure-Luau package runs on the Windows binary as it does on the others (decision 041: only native modules are out of scope on Windows).

**Status today:** not met. On a stock `windows-2025` runner, neoc 0.3.0's `neoc-x86_64-pc-windows-gnu.exe` exits with status 127 and prints nothing. It imports `libstdc++-6.dll`, MinGW's C++ runtime, which Windows doesn't ship. Luau is C++, and the release cross-compiles with MinGW without linking that runtime statically. Lute 1.0.0's Windows build ran the same tests on the same runner ([neoc-rc#2](https://github.com/flying-dice/neoc-rc/pull/2)). The release now links libstdc++ statically (a folder holding only `libstdc++.a`, searched first, because rustc's `-Wl,-Bdynamic` cancels `-static`) and checks the imports (2). Before publishing, it also starts the binary on a stock `windows-2025` runner and runs Luau (1, for Windows). Both checks are `scripts/windows-binary.luau` (`imports` and `smoke`), specced by [`scripts/features/windows-binary.feature`](../../../../scripts/features/windows-binary.feature): passes and refusals, run by the lint job. Criterion 3 waits for a release built that way.

## Related

- Decision: [An app ships as one `.app.ntar` per target](../decisions/041-an-app-ships-as-one-ntar-per-target.md)
- Story: [Run my Lute project on neoc unchanged](030-run-my-lute-project-unchanged.md)
