<script lang="ts">
  import PageFrame from "$lib/components/templates/PageFrame.svelte";
  import AdaptersTable from "$lib/components/organisms/AdaptersTable.svelte";
  import AdapterInstallForm from "$lib/components/organisms/AdapterInstallForm.svelte";
  import { adaptersData } from "$lib/data/adapters.svelte";

  const data = adaptersData();
</script>

<PageFrame testid="adapters-page" title="Adapters" description="Luau scripts that implement a port. They run on a sandboxed neoc VM on every node and reach only the hosts you grant. Telemetry is the first adapter-capable port." error={data.error}>
  <AdaptersTable adapters={data.adapters} busy={data.busy} ontoggle={data.toggle} onremove={data.remove} />
  <AdapterInstallForm busy={data.busy} oninstall={data.install} />
</PageFrame>
