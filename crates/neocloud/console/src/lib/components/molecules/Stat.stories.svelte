<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Stat from "./Stat.svelte";

  /** A small label over its value. */
  const { Story } = defineMeta({ title: "Molecules/Stat", component: Stat });
</script>

<Story name="Default">{#snippet template()}<div class="text-sm"><Stat label="Call budget">5000 ms</Stat></div>{/snippet}</Story>
