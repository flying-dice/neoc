<script lang="ts">
  import PageFrame from "$lib/components/templates/PageFrame.svelte";
  import RevisionsTable from "$lib/components/organisms/RevisionsTable.svelte";
  import { deploymentsData } from "$lib/data/deployments.svelte";

  let { app }: { app: string } = $props();
  const data = deploymentsData(() => app);
</script>

<PageFrame testid="deployments-page" title="Deployments" description="Every revision is kept. Make any of them live again, or preview one without changing what visitors get." error={data.error}>
  <RevisionsTable {app} revisions={data.revisions} loading={data.loading} busy={data.busy} onrollback={data.rollback} onaccept={data.accept} />
</PageFrame>
