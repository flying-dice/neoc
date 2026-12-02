---
type: decision
decided_on: 2026-12-02
---

# Local Luau files need no permission; native libraries do

A local Luau file loads without a prompt, because it runs in the same sandbox and can use only what was granted. A native library prompts, because it runs with the process's full power. A native library is allowed by its bare name.

## Rationale

Splitting a program into files should cost nothing. A native library is arbitrary machine code, so it is held to the same standard as any other module that can reach the machine.

## Related

- Story: [Require my own Luau files](../stories/008-require-my-own-luau-files.md)
- Story: [Use a native module](../stories/010-use-a-native-module.md)
- Design: [Native module contract](../designs/004-native-module-contract.md)
