<script lang="ts">
  import PageFrame from "$lib/components/templates/PageFrame.svelte";
  import CardGrid from "$lib/components/templates/CardGrid.svelte";
  import { Skeleton } from "$lib/components/ui/skeleton";
  import OverviewSummary from "$lib/components/organisms/OverviewSummary.svelte";
  import DeleteAppDialog from "$lib/components/organisms/DeleteAppDialog.svelte";
  import OverviewActions from "$lib/components/organisms/OverviewActions.svelte";
  import TryItCard from "$lib/components/organisms/TryItCard.svelte";
  import GlanceCard from "$lib/components/organisms/GlanceCard.svelte";
  import ResourcesCard from "$lib/components/organisms/ResourcesCard.svelte";
  import BindingsCard from "$lib/components/organisms/BindingsCard.svelte";
  import EndpointsCard from "$lib/components/organisms/EndpointsCard.svelte";
  import { overviewData } from "$lib/data/overview.svelte";

  let { app }: { app: string } = $props();
  const data = overviewData(() => app);
  let deleting = $state(false);
</script>

<PageFrame testid="overview-page" title={app} error={data.error}>
  {#snippet description()}<OverviewSummary {app} active={data.active} sourceLocation={data.sourceLocation} loading={data.loading} />{/snippet}
  {#snippet actions()}<OverviewActions {app} ondelete={() => { data.removal.reset(); deleting = true; }} />{/snippet}
  {#if data.bundleLoading}<Skeleton data-testid="overview-loading" class="h-48" />{/if}
  <CardGrid columns={3}>
    <TryItCard bind:method={data.form.method} bind:path={data.form.path} bind:body={data.form.body}
      result={data.state.result} failure={data.failure} onsend={data.invoke} />
    <GlanceCard {app} glance={data.glance} />
  </CardGrid>
  {#if data.resources.length > 0 || data.allowlist.length > 0 || data.bindings.length > 0}
    <CardGrid>
      <ResourcesCard resources={data.resources} />
      <BindingsCard {app} allowlist={data.allowlist} bindings={data.bindings} />
    </CardGrid>
  {/if}
  <EndpointsCard {app} origin={data.origin} />
</PageFrame>
<DeleteAppDialog bind:open={deleting} {app} busy={data.removal.busy} failure={data.removal.failure} blocked={data.removal.blocked} onconfirm={data.removal.run} />
