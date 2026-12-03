<script lang="ts">
  import PageFrame from "$lib/components/templates/PageFrame.svelte";
  import CardGrid from "$lib/components/templates/CardGrid.svelte";
  import Empty from "$lib/components/atoms/Empty.svelte";
  import NotFromReleasesCard from "$lib/components/organisms/NotFromReleasesCard.svelte";
  import SourceCard from "$lib/components/organisms/SourceCard.svelte";
  import WebhookCard from "$lib/components/organisms/WebhookCard.svelte";
  import ReleasesCard from "$lib/components/organisms/ReleasesCard.svelte";
  import { releasesData } from "$lib/data/releases.svelte";

  let { app }: { app: string } = $props();
  const data = releasesData(() => app);
  const view = $derived(data.view);
</script>

<PageFrame testid="releases-page" title="Releases" description="This app is installed from release archives. Each release's archive is the app's directory with its neocloud.json at the root." error={data.error}>
  {#if view === undefined}
    <Empty testid="releases-loading">Loading…</Empty>
  {:else if view === null}
    <NotFromReleasesCard />
  {:else}
    <CardGrid>
      <SourceCard {view} hostLabel={data.hostLabel} hints={data.hints} busy={data.busy} onsave={data.save} onsavesource={data.saveSource}
        onremovetoken={data.removeToken} onsync={data.sync} onremove={data.remove} />
      {#if data.webhook}<WebhookCard webhook={data.webhook} />{/if}
    </CardGrid>
    <ReleasesCard app={view.app} sourceTitle={view.source_title} releases={data.releases} busy={data.busy} ondeploy={data.deploy} onaccept={data.accept} />
  {/if}
</PageFrame>
