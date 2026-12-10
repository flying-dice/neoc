# Install dependencies before sealing the app

An explicit `neoc install` resolves a public GitHub revision and writes files and aliases into the project. Installing FlipbookBatteries v0.9.0 also installs its declared Lute v1.0.0 dependency. A release made with the native module workflow supplies the selected platform's binary and checksum. The install checks its manifest, architecture and ABI before exposing it to the app. Developers can then build with local inputs. Loading the installed library still requires its existing per-module grant.

[Executable install scenarios](../../../crates/neoc/features/040-install-a-package-by-name.feature) · [Pinned FlipbookBatteries manifest](https://github.com/flipbook-labs/flipbook-batteries/blob/v0.9.0/loom.config.luau) · [Hyper release](https://github.com/flying-dice/neoc-vnd-hyper/releases/tag/v0.1.1)
