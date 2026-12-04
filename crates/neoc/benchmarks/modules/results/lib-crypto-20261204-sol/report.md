# lib:crypto

Original source.

Target. AES-256-GCM decrypt of 36,880 authenticated ciphertext bytes to 36,864 original bytes with AAD Guard. ChaCha20-Poly1305 encryption of a fixed 12-byte message

Luau output creation (76), AES CTR (32), Polyval (32) and memmove (14) dominated. The aead convenience method copies an already-owned ciphertext before invoking the in-place implementation.

Pass the binding-owned ciphertext directly to the same authenticated in-place decrypt operation. Preserve authenticated output, input-length precedence, and the generic authentication error.

Top exclusive CPU weights across 204 recorded samples were `luaS_newlstr(lua_State*, char const*, unsigned long)` 38.6%, `<polyval::Polyval as universal_hash::UhfBackend>::proc_par_blocks` 16.0%, `<&aes::Aes256 as cipher::block::BlockCipherEncrypt>::encrypt_with_backend::<<ctr::ctr_core::CtrCore<_, _> as cipher::stream::core_api::StreamCipherCore>::process_with_backend::Closure<ctr::flavors::ctr32::Ctr32BE, typenum::uint::UInt<typenum::uint::UInt<typenum::uint::UInt<typenum::uint::UInt<typenum::uint::UInt<typenum::uint::UTerm, typenum::bit::B1>, typenum::bit::B0>, typenum::bit::B0>, typenum::bit::B0>, typenum::bit::B0>, cipher::stream::core_api::ApplyBlocksCtx<typenum::uint::UInt<typenum::uint::UInt<typenum::uint::UInt<typenum::uint::UInt<typenum::uint::UInt<typenum::uint::UTerm, typenum::bit::B1>, typenum::bit::B0>, typenum::bit::B0>, typenum::bit::B0>, typenum::bit::B0>>>>` 15.8%.

## Paired measurements

- First candidate scored review, +5.37% (5/7), guard -1.96%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | aes256-gcm-decrypt | 7,277 | 14.569 | 13.451 | +5.37% |
  | chacha20-poly1305-short-encrypt | 79,326 | 1.180 | 1.221 | -1.96% |

- First integrated binary scored review, +0.51% (4/7), guard -0.25%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | aes256-gcm-decrypt | 6,246 | 16.014 | 16.017 | +0.51% |
  | chacha20-poly1305-short-encrypt | 97,896 | 1.054 | 1.047 | -0.25% |


The identical-binary control scored stable (aes256-gcm-decrypt -0.21%, chacha20-poly1305-short-encrypt -1.04%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-crypto.luau)
