<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import GlanceCard from "./GlanceCard.svelte";
  import { emptyGlance, glance } from "$lib/data/mocks/fixtures";

  /** The project at a glance. */
  const { Story } = defineMeta({ title: "Organisms/GlanceCard", component: GlanceCard, args: { app: "notes" }, render: narrow });
  type Args = Parameters<typeof GlanceCard>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-80"><GlanceCard {...args} /></div>{/snippet}

<Story name="Busy project" args={{ glance }} />
<Story name="Empty project" args={{ glance: emptyGlance }} />
