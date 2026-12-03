<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import SecretsCard from "./SecretsCard.svelte";
  import { secrets } from "$lib/data/mocks/fixtures";

  /** The app's secrets. */
  const { Story } = defineMeta({
    title: "Organisms/SecretsCard",
    component: SecretsCard,
    args: { busy: false, onset: async () => true, ondelete: () => {} },
    render: narrow,
  });
  type Args = Parameters<typeof SecretsCard>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-[36rem]"><SecretsCard {...args} /></div>{/snippet}

<Story name="Secrets" args={{ secrets }} />
<Story name="None" args={{ secrets: [] }} />
<Story name="Busy" args={{ secrets: secrets.slice(0, 1), busy: true }} />
