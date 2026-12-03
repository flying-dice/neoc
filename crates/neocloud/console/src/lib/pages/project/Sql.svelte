<script lang="ts">
  import PageFrame from "$lib/components/templates/PageFrame.svelte";
  import SplitLayout from "$lib/components/templates/SplitLayout.svelte";
  import TablesList from "$lib/components/organisms/TablesList.svelte";
  import SqlConsole from "$lib/components/organisms/SqlConsole.svelte";
  import { sqlData } from "$lib/data/sql.svelte";

  let { app }: { app: string } = $props();
  const data = sqlData(() => app);
</script>

<PageFrame testid="sql-page" title="SQL" description="The app's own Postgres schema, queried as the app's role (it can't see other apps or the platform). ⌘↵ runs.">
  <SplitLayout width="14rem">
    {#snippet sidebar()}<TablesList tables={data.state.tables} onopen={data.open} />{/snippet}
    <SqlConsole bind:statement={data.state.statement} busy={data.busy} rows={data.state.rows} affected={data.state.affected}
      ms={data.state.ms} failure={data.failure} onrun={data.run} />
  </SplitLayout>
</PageFrame>
