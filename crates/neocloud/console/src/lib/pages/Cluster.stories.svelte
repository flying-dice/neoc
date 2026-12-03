<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Cluster from "./Cluster.svelte";
  import { mockBefore } from "$lib/data/mocks/mockApi";

  /** The cluster page. Rendered on the fake control API: no network. */
  const { Story } = defineMeta({ title: "Pages/Cluster", component: Cluster, parameters: { layout: "fullscreen" } });
</script>

<Story name="Ready" beforeEach={mockBefore("ready")} />
<Story name="Empty" beforeEach={mockBefore("empty")} />
<Story name="Loading" beforeEach={mockBefore("loading")} />
<Story name="Error" beforeEach={mockBefore("error")} />
<Story name="Bad response" beforeEach={mockBefore("malformed")} />
