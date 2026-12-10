# Installing packages published from fresh public scaffolds

The Linux x64 neoc built from commit `c44d4f648a95309d739dac515e1425100d6efe7e` generated a Luau library and a Rust library with `neoc init`. Each author shared a clean Git commit to a new public repository, published version 0.1.0 and repeated the publish command at that commit. The release IDs, publication times and tagged commits matched across retries. [neoc candidate](https://github.com/flying-dice/neoc/commit/c44d4f648a95309d739dac515e1425100d6efe7e)

| Package | Tagged source commit | GitHub release ID |
| --- | --- | --- |
| [Luau v0.1.0](https://github.com/flying-dice/neoc-qualification-luau/releases/tag/v0.1.0) | `4ddfd9afe0dca2369b1c73936b6358e4e237a5a6` | 476652950 |
| [Native v0.1.0](https://github.com/flying-dice/neoc-qualification-native/releases/tag/v0.1.0) | `b746f0945af833f3b9294ac13cbbf8eb1807c529` | 476664866 |

The native workflow built neoc from the candidate commit on Linux x64, Linux ARM64 and macOS ARM64. Each hosted runner checked the archive, loaded its library with the `greeting` grant and verified refusal without that grant. The release health record reported ABI `neoc-module/1 luau/740 mlua/0.12.2`. All seven asset IDs, sizes and digests matched after the retry. [Hosted release run](https://github.com/flying-dice/neoc-qualification-native/actions/runs/48548195829) · [Release health record](https://github.com/flying-dice/neoc-qualification-native/releases/download/v0.1.0/neoc-health-v1.json)

| Native archive target | SHA-256 |
| --- | --- |
| x86_64-unknown-linux-gnu | `9ad9c1f111552dde8903556b2381b90790052e37475c19816252adcf3fc7b8aa` |
| aarch64-unknown-linux-gnu | `4c44763f965a05b81efec9ee2379bdfdce2c8926625020d17bd88d0385ef1147` |
| aarch64-apple-darwin | `dae6df8f9aa9771897caa67b0d67226c5191e8b1a927d79e8778c371b575e73b` |

Fresh consumers installed the Luau source and all three native targets without GitHub credentials. The Linux x64 consumer printed `hello, customer` using the Luau package. The native consumer reported `permission denied` without a grant and printed `hello, customer` with `--allow greeting`. Run the Linux native check in an empty directory.

```sh
neoc install flying-dice/neoc-qualification-native@v0.1.0
neoc run --no-prompt -e 'print(require("@greeting").greet("customer"))'
neoc run --no-prompt --allow greeting -e 'print(require("@greeting").greet("customer"))'
```
