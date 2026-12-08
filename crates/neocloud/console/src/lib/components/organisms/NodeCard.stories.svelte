<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import NodeCard from "./NodeCard.svelte";
  import { nodeViews } from "$lib/data/mocks/fixtures";

  /** One node: health, heartbeat and the apps it has loaded. */
  const { Story } = defineMeta({ title: "Organisms/NodeCard", component: NodeCard, render: narrow });
</script>

{#snippet narrow(args: { node: (typeof nodeViews)[number]; servingYou?: boolean; clusterNative?: string[] })}
  <div class="w-[28rem]"><NodeCard {...args} /></div>
{/snippet}

<Story name="Serving you" args={{ node: nodeViews[0]!, servingYou: true }} />
<Story name="Healthy" args={{ node: nodeViews[1]! }} />
<Story name="Missing, nothing loaded" args={{ node: nodeViews[2]! }} />

<!-- native modules a node offers (none until NEOC-768 lands .app.ntar natives): what this node has, and what other nodes have that it lacks -->
<Story name="Native modules installed" args={{ node: nodeViews[0]! }} />
<Story name="Missing a native module the cluster has" args={{ node: nodeViews[1]!, clusterNative: ["hello_native", "sqlite_ext"] }} />
