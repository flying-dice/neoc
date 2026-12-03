<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import NodeGrid from "./NodeGrid.svelte";
  import { nodeViews } from "$lib/data/mocks/fixtures";

  /** The cluster's nodes, three to a row. */
  const { Story } = defineMeta({ title: "Organisms/NodeGrid", component: NodeGrid, parameters: { layout: "fullscreen" } });
</script>

<Story name="Three nodes" args={{ nodes: nodeViews, servedBy: "node-a" }} />
<Story name="One node" args={{ nodes: [nodeViews[1]!] }} />
