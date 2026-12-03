<script lang="ts">
  import NodeCard from "./NodeCard.svelte";
  import type { NodeView } from "$lib/types";

  /** The cluster's nodes, three to a row. `servedBy` is the node that answered the console. */
  let { nodes, servedBy }: { nodes: NodeView[]; servedBy?: string } = $props();
  /** Every native module installed on any node: a node without one of them is shown as missing it. */
  const clusterNative = $derived([...new Set(nodes.flatMap((node) => node.native))].sort());
</script>

<div data-testid="node-grid" class="grid gap-4 lg:grid-cols-3">
  {#each nodes as node (node.name)}
    <NodeCard {node} {clusterNative} servingYou={node.name === servedBy} />
  {/each}
</div>
