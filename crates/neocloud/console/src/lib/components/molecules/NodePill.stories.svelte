<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import NodePill from "./NodePill.svelte";
  import { nodeViews } from "$lib/data/mocks/fixtures";

  /** A node on the dark hero banner. */
  const { Story } = defineMeta({
    title: "Molecules/NodePill",
    component: NodePill,
    args: { href: "#/cluster" },
    render: dark,
  });
</script>

{#snippet dark(args: { node: (typeof nodeViews)[number]; href: string })}
  <div class="rounded-xl bg-[#150f33] p-4 text-white"><NodePill {...args} /></div>
{/snippet}

<Story name="Healthy" args={{ node: nodeViews[0]! }} />
<Story name="Missing" args={{ node: nodeViews[2]! }} />
