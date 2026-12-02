<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Releases from "./Releases.svelte";
  import { mockBefore } from "$lib/data/mocks/mockApi";

  /** The project Releases page. Rendered on the fake control API: no network. */
  const { Story } = defineMeta({ title: "Pages/Project/Releases", component: Releases, parameters: { layout: "fullscreen" }, args: { app: "notes" } });
</script>

<Story name="Ready" beforeEach={mockBefore("ready")} />
<Story name="Empty" beforeEach={mockBefore("empty")} />
<Story name="Loading" beforeEach={mockBefore("loading")} />
<Story name="Error" beforeEach={mockBefore("error")} />
<Story name="Bad response" beforeEach={mockBefore("malformed")} />
<Story name="Release needs approval" beforeEach={mockBefore("held")} />
<Story name="Accept fails" beforeEach={mockBefore("accept-failing")} />
