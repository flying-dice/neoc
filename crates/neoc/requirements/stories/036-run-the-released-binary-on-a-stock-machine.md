---
type: story
importance: "Must have"
---

# Run the released binary on a stock machine

As someone installing neoc, I want the binary for my platform to start with nothing else installed, so that downloading it and checking its sum is all the setup there is, on Windows as on Linux and macOS.

## Acceptance criteria

1. Each `neoc-<target>` release asset starts on a stock machine of its platform, with no compiler runtime or other library installed.
2. The Windows binary imports only DLLs that Windows ships. The release refuses to publish a build that imports any other DLL and names that DLL.
3. A pure-Luau package runs on the Windows binary as it does on the others (decision 041: only native modules are out of scope on Windows). Before publication, the stock Windows runner starts the staged executable and runs a folder package with a relative require. The smoke check must work from a fresh checkout with only Windows system directories on PATH.

**Verified in v0.4.0-alpha.2, 10 December 2026.** All three criteria passed. The four public binaries installed and ran the same Luau package after download and checksum verification. Both Linux architectures also ran it offline on stock Ubuntu 22.04. macOS used system libraries and frameworks. The Windows binary passed the import audit and ran with only Windows system directories on PATH. [Published asset verification](../../../../_docs/packages/log/2026-12-10-alpha2-published-platforms.md) · [Hosted consumer checks](https://github.com/flying-dice/neoc-qualification-luau/actions/runs/48573526763)

**Earlier v0.3.3 result.** The v0.3.3 asset imports MinGW’s `libstdc++-6.dll`. With a fresh profile and Windows system directories on PATH, both `--version` and a pure-Luau run exited with Windows status `0xC0000135` before printing anything. The tag’s Ubuntu cross-build succeeded and uploaded the executable. Its workflow had no Windows smoke job. This also affected v0.3.0 on a stock Windows runner. [v0.3.3 build](https://github.com/flying-dice/neoc/actions/runs/48403002150/job/148658111215) · [v0.3.0 stock-runner finding](https://github.com/flying-dice/neoc-rc/pull/2)

**Candidate qualification.** The corrected workflow links MinGW's C++ runtime statically. A release dry run passed the import check and ran Luau on a stock `windows-2025` x86-64 runner. A local release-profile build of `5ca15cbc` also passed the PE audit, the smoke test and a pure-Luau folder package with a relative import on Windows AMD64. The release gate checks the exact executable before publishing. These checks preceded the published Alpha.2 verification above. [PE import check](https://github.com/flying-dice/neoc/actions/runs/48116808159/job/147656776050) · [Stock Windows smoke test](https://github.com/flying-dice/neoc/actions/runs/48116808159/job/147661371131) · [Checks and artifact evidence](../../../../_docs/packages/log/2026-12-10-windows-release-runtime.md)

## Related

- Decision: [An app ships as one `.app.ntar` per target](../decisions/041-an-app-ships-as-one-ntar-per-target.md)
- Story: [Run my Lute project on neoc unchanged](030-run-my-lute-project-unchanged.md)
