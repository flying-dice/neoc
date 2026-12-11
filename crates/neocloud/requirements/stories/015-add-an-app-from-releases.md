---
type: story
importance: "Must have"
---

# Add an app from releases

As an operator, I want to add an app by giving its host, repository, token and asset pattern, so that it installs from its releases without a pipeline of NeoCloud's.

## Acceptance criteria

- Projects' Add project dialog offers GitHub Releases and GitLab Releases as separate choices. Each form takes an app name, a host (empty means github.com or gitlab.com; a self-hosted GitHub or GitLab is given by its URL), the repository or its URL, an optional token, an asset pattern and a required choice between Manual and Automatic deployment, each field with a visible label.
- The host, repository and token are checked before anything is stored; a failure says which of them is wrong.
- The token is stored encrypted, is never shown again and is sent only to its own host.
- Several apps can come from one repository by giving each its own asset pattern.
- No platform-wide source or account is required or offered.
- An app added from releases is a draft, not served, until a release is live; a first release that declares modules waits for approval.
- An asset pattern can select one target-specific sealed `.app.ntar` or `.app.ntar.gz`. The node applies its sealed app checks, including target and ABI, before storing the revision. Preview, approval and deployment use the verified artifact, including its binary public assets. Preview and a held release grant no modules. A blank pattern still selects only an ordinary text package.

**Status today:** criteria 1–7 met. The [catalog browser checks](../../../../spec/neocloud/ui/test_015_catalog.py) cover the separate source choices, form labels and host hints, successful release setup, and rejection of a bad token (criterion 3: the token is sealed under the cluster key; a single node makes its own on its first start, a cluster node given none stores it as plain text and warns loudly at start). The [catalog acceptance suite](../../../../spec/neocloud/test_015_add_from_releases.luau) covers sealed archives, approval, exact binary asset bytes and restart.

Evidence from the code: (2) for example `refused the token`, or a location the token cannot read. (4) a release with several matching archives and no pattern says to set one.

## Notes

See [Keep the source with the project](../decisions/007-keep-the-source-with-the-project.md).

From the code: the asset pattern is a file name with `*` as a wildcard (letters, digits and `. _ - + *`, 200 characters at most); with none, the release's only `.tar.gz`, `.zip` or `.luau` is taken. Auto-deploy and Preview prereleases both default on. The app's webhook secret is made when the app is added.

See [Keep the source with the project](../decisions/007-keep-the-source-with-the-project.md).

## Related

- Design: [Console: Projects](../designs/003-console-projects.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
