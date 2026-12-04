# std:io

Original source.

Construct a Reader from a 56 KiB binary string and consume it completely; guard consumes the first CRLF-delimited line. This isolates in-memory byte I/O.

125 CPU leaf samples were Lua string intern/creation and 28 were in memmove. The public path returns a full Lua string.

Retain the existing Reader implementation. Sharing an original Lua string through the general Reader abstraction would change VM ownership and lifetime for a gain to only one source.

Top exclusive CPU weights across 196 recorded samples were `luaS_newlstr(lua_State*, char const*, unsigned long)` 65.6%, `_platform_memmove` 15.5%, `_platform_memcmp` 8.4%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, +0.95% (5/7), guard +0.64%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | read-all-56-kib-string | 6,177 | 16.209 | 16.316 | +0.95% |
  | read-first-crlf-line | 120,906 | 0.844 | 0.825 | +0.64% |


The identical-binary control scored stable (read-all-56-kib-string +0.26%, read-first-crlf-line -1.69%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/std-io.luau)
