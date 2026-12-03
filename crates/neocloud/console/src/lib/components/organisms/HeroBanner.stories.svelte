<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import HeroBanner from "./HeroBanner.svelte";
  import { nodeViews } from "$lib/data/mocks/fixtures";

  /** The dark banner on the projects page. */
  const { Story } = defineMeta({ title: "Organisms/HeroBanner", component: HeroBanner });
</script>

<Story name="With nodes" args={{ nodes: nodeViews }} />
<Story name="Loading" args={{ nodes: undefined }} />
<Story name="Error" args={{ error: "connection refused" }} />
