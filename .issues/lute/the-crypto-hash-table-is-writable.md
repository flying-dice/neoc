# The table `crypto.hash` is writable

- **What:** Lute v1.0.0's `definitions/crypto.luau` freezes `crypto.hash` (`table.freeze({ md5 = ..., ... })`), but `lute/crypto/src/crypto.cpp` builds it (`makeHashFunctionMap`) and never sets it read-only, so a script can replace `crypto.hash.md5` (only `crypto`, `secretbox` and `password` are read-only).
- **See it:** `local crypto = require("@lute/crypto") print(table.isfrozen(crypto.hash)) crypto.hash.md5 = 1` prints `false` and raises nothing under Lute v1.0.0 (macOS release binary); neoc raises `attempt to modify a readonly table`.
- **neoc:** `crypto.hash` is frozen, as the definition says; a script that works under Lute cannot depend on writing to it. Recorded in story 030's coverage-round progress and in the crate's feature `digest-a-message`.
- **Found:** 2026-12-07, per-crate coverage round for `neoc-vm-lute-crypto`.
