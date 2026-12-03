<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import PendingCard from "./PendingCard.svelte";
  import { bundle, queueSnapshot } from "$lib/data/mocks/fixtures";

  /** Each queue's pending count. */
  const { Story } = defineMeta({ title: "Organisms/PendingCard", component: PendingCard, render: narrow });
  type Args = Parameters<typeof PendingCard>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-80"><PendingCard {...args} /></div>{/snippet}

<Story name="Queues" args={{ names: Object.keys(bundle.queues).sort(), pending: queueSnapshot.pending, maxRetries: Object.fromEntries(Object.entries(bundle.queues).map(([name, q]) => [name, q.max_retries])) }} />
<Story name="No queues" args={{ names: [], pending: {}, maxRetries: {} }} />
