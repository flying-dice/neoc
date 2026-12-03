<script lang="ts">
  import PageFrame from "$lib/components/templates/PageFrame.svelte";
  import CardGrid from "$lib/components/templates/CardGrid.svelte";
  import QueuesActions from "$lib/components/organisms/QueuesActions.svelte";
  import PendingCard from "$lib/components/organisms/PendingCard.svelte";
  import SendMessageCard from "$lib/components/organisms/SendMessageCard.svelte";
  import DeadLetters from "$lib/components/organisms/DeadLetters.svelte";
  import { queuesData } from "$lib/data/queues.svelte";

  let { app }: { app: string } = $props();
  const data = queuesData(() => app);
</script>

<PageFrame testid="queues-page" title="Queues" description={'Messages the app sends with require("neocloud:queue").send and handles with on_message: delivered at least once, retried with backoff, dead-lettered after max_retries.'} error={data.error} notice={data.notice}>
  {#snippet actions()}<QueuesActions adapter={data.adapter} />{/snippet}
  <CardGrid columns={3}>
    <PendingCard names={data.names} pending={data.pending} maxRetries={data.maxRetries} />
    <SendMessageCard names={data.names} bind:queue={data.form.queue} bind:body={data.form.body} bind:delay={data.form.delay} onsend={data.send} />
  </CardGrid>
  <DeadLetters letters={data.letters} onredrive={data.redrive} />
</PageFrame>
