<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import OverviewActions from "./OverviewActions.svelte";

  /** The overview's header buttons. */
  const { Story } = defineMeta({ title: "Organisms/OverviewActions", component: OverviewActions, args: { app: "notes", ondelete: () => {} }, render: row });
  type Args = Parameters<typeof OverviewActions>[1];
</script>

{#snippet row(args: Args)}<div class="flex gap-2"><OverviewActions {...args} /></div>{/snippet}

<Story name="Default" />
