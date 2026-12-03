<script lang="ts">
  import PageFrame from "$lib/components/templates/PageFrame.svelte";
  import LogsToolbar from "$lib/components/organisms/LogsToolbar.svelte";
  import LogViewer from "$lib/components/organisms/LogViewer.svelte";
  import { logsData } from "$lib/data/logs.svelte";

  let { app }: { app: string } = $props();
  const data = logsData(() => app);
</script>

<PageFrame testid="logs-page" title="Logs" description="What the app prints and logs, its handler errors, and what the platform did with it (releases found, deploys, loads, dead letters), from every node, newest at the bottom. Also on the terminal: neocloud logs {app} --follow." error={data.state.failure}>
  {#snippet actions()}
    <LogsToolbar level={data.state.level} paused={data.state.paused} onlevel={(l) => (data.state.level = l)} ontogglepause={data.togglePause} onclear={data.clear} />
  {/snippet}
  <LogViewer lines={data.state.lines} paused={data.state.paused} />
</PageFrame>
