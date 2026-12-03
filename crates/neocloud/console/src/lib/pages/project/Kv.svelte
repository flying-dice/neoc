<script lang="ts">
  import PageFrame from "$lib/components/templates/PageFrame.svelte";
  import KvToolbar from "$lib/components/organisms/KvToolbar.svelte";
  import KvTable from "$lib/components/organisms/KvTable.svelte";
  import { kvData } from "$lib/data/kv.svelte";

  let { app }: { app: string } = $props();
  const data = kvData(() => app);
</script>

<PageFrame testid="kv-page" title="Key-value" description={'What the app keeps with require("neocloud:kv"): JSON values by key, with optional expiry. Click a row to see the whole value.'} error={data.error}>
  {#snippet actions()}
    <KvToolbar namespaces={data.namespaces} namespace={data.state.namespace} bind:prefix={data.state.prefix} onnamespace={(ns) => (data.state.namespace = ns)} />
  {/snippet}
  <KvTable entries={data.entries} loading={data.loading} prefix={data.state.prefix} open={data.state.open} ontoggle={data.toggle} />
</PageFrame>
