<script lang="ts">
  import PageFrame from "$lib/components/templates/PageFrame.svelte";
  import Empty from "$lib/components/atoms/Empty.svelte";
  import NodeGrid from "$lib/components/organisms/NodeGrid.svelte";
  import PlatformOverview from "$lib/components/organisms/PlatformOverview.svelte";
  import { clusterData } from "$lib/data/cluster.svelte";

  const data = clusterData();
</script>

<PageFrame testid="cluster-page" title="Cluster" description="Identical nodes sharing one Postgres. Each loads an app on its first request and unloads it when idle." error={data.error}>
  <NodeGrid nodes={data.nodes ?? []} servedBy={data.servedBy} />
  {#if data.platform}<PlatformOverview platform={data.platform} />{/if}
  {#if data.loading}<Empty testid="cluster-loading">Loading…</Empty>{/if}
</PageFrame>
