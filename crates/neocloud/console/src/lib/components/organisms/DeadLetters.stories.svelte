<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import DeadLetters from "./DeadLetters.svelte";
  import { deadLetters } from "$lib/data/mocks/fixtures";

  /** Messages that ran out of retries. */
  const { Story } = defineMeta({
    title: "Organisms/DeadLetters",
    component: DeadLetters,
    args: { onredrive: () => {} },
    render: stacked,
  });
  type Args = Parameters<typeof DeadLetters>[1];
</script>

{#snippet stacked(args: Args)}<div class="flex w-[56rem] flex-col gap-4"><DeadLetters {...args} /></div>{/snippet}

<Story name="Letters" args={{ letters: deadLetters }} />
<Story name="None" args={{ letters: [] }} />
