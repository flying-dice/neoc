<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Kv from "./Kv.svelte";
  import { mockBefore } from "$lib/data/mocks/mockApi";

  /** The project Key-value page. Rendered on the fake control API: no network. */
  const { Story } = defineMeta({ title: "Pages/Project/Key-value", component: Kv, parameters: { layout: "fullscreen" }, args: { app: "notes" } });
</script>

<Story name="Ready" beforeEach={mockBefore("ready")} />
<Story name="Empty" beforeEach={mockBefore("empty")} />
<Story name="Loading" beforeEach={mockBefore("loading")} />
<Story name="Error" beforeEach={mockBefore("error")} />
<Story name="Bad response" beforeEach={mockBefore("malformed")} />
