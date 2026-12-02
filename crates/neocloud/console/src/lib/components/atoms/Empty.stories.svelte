<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Empty from "./Empty.svelte";

  /** A centred, muted message for a region with nothing in it (or still loading). */
  const { Story } = defineMeta({ title: "Atoms/Empty", component: Empty });
</script>

<Story name="Empty">{#snippet template()}<Empty>No keys yet.</Empty>{/snippet}</Story>
<Story name="Loading">{#snippet template()}<Empty>Loading…</Empty>{/snippet}</Story>
