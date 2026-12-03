<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import SendMessageCard from "./SendMessageCard.svelte";

  /** Send a test message to a queue. */
  const { Story } = defineMeta({
    title: "Organisms/SendMessageCard",
    component: SendMessageCard,
    args: { names: ["emails", "thumbs"], onsend: () => {} },
    render: narrow,
  });
  type Args = Parameters<typeof SendMessageCard>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-[40rem]"><SendMessageCard {...args} /></div>{/snippet}

<Story name="Ready" args={{ queue: "thumbs", body: '{"task": "resize"}', delay: 0 }} />
<Story name="No queue chosen" args={{ queue: "", body: "" }} />
