<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Code from "./Code.svelte";
  import { mockBefore } from "$lib/data/mocks/mockApi";

  /** The project Code page. Rendered on the fake control API: no network. */
  const { Story } = defineMeta({ title: "Pages/Project/Code", component: Code, parameters: { layout: "fullscreen" }, args: { app: "notes" } });
</script>

<Story name="Ready" beforeEach={mockBefore("ready")} />
<Story name="Empty" beforeEach={mockBefore("empty")} />
<Story name="Loading" beforeEach={mockBefore("loading")} />
<Story name="Error" beforeEach={mockBefore("error")} />
<Story name="Bad response" beforeEach={mockBefore("malformed")} />
