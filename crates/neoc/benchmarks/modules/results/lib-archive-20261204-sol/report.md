# lib:archive

Shipped change.

Target. Read the last 1,024-byte deflated member of a 64-member in-memory ZIP Guard. List all 64 members of the same ZIP and check representative metadata

The ZIP central-header parser and archive constructor took 26 and 23 samples. Inserting the parsed entries into the index took another 11 samples.

Share the lazily parsed central directory for each immutable ZIP handle, cloning an independent reader cursor for every operation. Keep lazy parse failures and extraction caps.

Top exclusive CPU weights across 200 recorded samples were `[unresolved]` 15.3%, `miniz_oxide::inflate::core::init_tree` 13.6%, `zip::read::central_header_to_zip_file_inner::<core::io::cursor::Cursor<&[u8]>>` 11.9%.

## Paired measurements

- First candidate scored keep, +52.85% (7/7), guard +16.93%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `d71c35183da0` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | zip-read-entry | 11,925 | 8.154 | 3.871 | +52.85% |
  | zip-list-entries | 3,540 | 31.476 | 26.133 | +16.93% |

- First integrated binary scored keep, +52.03% (7/7), guard +17.01%.

  | Workload | Iterations per sample | `36c3f0907394` baseline µs/call | `5affbc33147b` candidate µs/call | Median paired reduction |
  | --- | ---: | ---: | ---: | ---: |
  | zip-read-entry | 9,973 | 9.358 | 4.470 | +52.03% |
  | zip-list-entries | 3,133 | 39.999 | 33.679 | +17.01% |


The identical-binary control scored stable (zip-read-entry -0.31%, zip-list-entries +1.11%). It used a 100 ms calibration target and a cap of 1,000,000 iterations per sample. Additional grants were none.

[Control](control.json) · [First candidate](first-candidate.json) · [Final comparison](comparison.json) · [CPU weights](profile/summary.json) · [Sampled leaves](profile/hottest-leaves.json) · [Public Luau fixture](../../cases/lib-archive.luau)
