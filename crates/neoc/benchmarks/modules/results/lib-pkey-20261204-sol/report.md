# lib:pkey

Original source.

Target. RFC 8032 test 1 deterministic Ed25519 sign with a parsed private key and empty message Guard. Verify the 64-byte recorded signature with the corresponding public key

The Ed25519 signing profile is dominated by Dalek field multiplication (73), repeated squaring (34), and constant-time conditional assignment (33).

Keep the original implementation. The application already reuses a parsed key, and the dominant constant-time arithmetic belongs to the cryptographic dependency.

Top exclusive CPU weights across 204 recorded samples were `<&curve25519_dalek::backend::serial::u64::field::FieldElement51 as core::ops::arith::Mul>::mul` 35.9%, `<curve25519_dalek::backend::serial::u64::field::FieldElement51>::pow2k` 18.5%, `<curve25519_dalek::backend::serial::curve_models::AffineNielsPoint as subtle::ConditionallySelectable>::conditional_assign` 17.5%.

## Paired measurements

- First candidate has no scored comparison.
- First integrated binary scored review, +0.56% (4/7), guard +0.05%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | ed25519-sign | 9,232 | 9.659 | 9.605 | +0.56% |
  | ed25519-verify | 4,415 | 21.409 | 21.155 | +0.05% |


The identical-binary control scored stable (ed25519-sign -0.06%, ed25519-verify -1.04%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-pkey.luau)
