<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import ResourcesCard from "./ResourcesCard.svelte";
  import { resources } from "$lib/data/mocks/fixtures";

  /** What the app owns besides its defaults. */
  const { Story } = defineMeta({ title: "Organisms/ResourcesCard", component: ResourcesCard, render: narrow });
  type Args = Parameters<typeof ResourcesCard>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-[28rem]"><ResourcesCard {...args} /></div>{/snippet}

<Story name="Several" args={{ resources }} />
<Story name="None" args={{ resources: [] }} />
