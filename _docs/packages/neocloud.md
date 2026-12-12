# Packages in a NeoCloud app

## Install a published package

Run the following command from your app source directory. Supply `--dir DIR` to name a different project. Install the matching `neoc` executable on your path or point `NEOC_BIN` to it.

```sh
neocloud install FlipbookBatteries --app hello
```

The CLI asks the node for its target, installs the dependency into your local project with `neoc install`, then runs `neoc build` and sends the sealed revision. Commit the generated dependency manifest and aliases with your source. Admission checks the archive before changing the live revision. Existing app grants carry over. A native library needs an explicit grant for its library name. [Package names and versions](neoc.md) · [Native grants](../native-modules/neocloud.md) · [Named native dependency check](log/2026-12-10-installing-a-dependency-from-app-source.md)

If the active revision at admission differs from the one the CLI read, the node returns HTTP 409 and keeps the winning revision and its grants. Reconcile your local project with the newly deployed source before rerunning the install. A custom HTTP client can request the same check by supplying `base_revision` on its sealed upload. [Concurrent dependency installs](log/2026-12-10-concurrent-dependency-installs.md)

## Deploy a local app package from the console

Open the destination app’s **Deployments** page, select the built package, and choose **Deploy package**. The revision label defaults to the filename. The new revision goes live after the node accepts it. Existing grants carry over and any new requests are shown as pending. Use **Make live** beside the previous revision to restore it. [Deployment requirements](../../crates/neocloud/requirements/stories/032-manage-one-app-in-the-console.md)

## Install a published app

```sh
neocloud init hello
cd hello
neocloud dev
```

Open `/apps/hello/` on the local node, edit `main.luau` and save to see the change. Stop the dev process when ready to package. From the generated project, create a release archive of the files that make up the app.

```sh
tar -czf ../hello.tar.gz main.luau neocloud.json public
```

Attach `hello.tar.gz` to a stable GitHub or GitLab release. In the destination node’s catalogue, configure a source for the app `hello` with that repository, the asset pattern `hello.tar.gz` and automatic deployment off. Run the following command against that node, with `NEOCLOUD_URL` and, when required, `NEOCLOUD_TOKEN` set.

```sh
neocloud install hello
```

The result identifies the release and revision. If it returns `needs_approval`, inspect the requested modules and accept the release when appropriate. The starter app then serves its version at `/apps/hello/`. [Release sources](../../crates/neocloud/README.md#the-catalog-apps-from-release-archives) · [Named install API](../../crates/neocloud/requirements/designs/002-control-api-and-mcp.md) · [Development and release checks](../../spec/neocloud/test_043_develop_and_publish_an_app.luau)

### Install a sealed release

Publish the `.app.ntar` or `.app.ntar.gz` built for the destination node's target. In **Projects → Add project → GitHub Releases** or **GitLab Releases**, set **Asset pattern** to match that one file, for example `hello-*-linux_x64.app.ntar`. An empty pattern still selects an ordinary text archive. When switching an existing project to a sealed archive, publish it under a new tag so the catalog can build it as a new release.

The node verifies the seal, target and ABI before storing the revision. **Preview** and a release waiting for approval use the app's current grants. If the entry needs a module as it starts, its preview can open once that module is granted. Review the requested modules and choose **Accept** to grant them and make the stored revision live. Public files, including PNGs, use the app's normal URLs. [Release catalog](../../crates/neocloud/README.md#the-catalog-apps-from-release-archives) · [Sealed release verification](log/2026-12-11-sealed-apps-in-the-release-catalog.md)
