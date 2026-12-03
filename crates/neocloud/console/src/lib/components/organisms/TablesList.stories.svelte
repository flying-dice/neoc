<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import TablesList from "./TablesList.svelte";
  import { sqlTables } from "$lib/data/mocks/fixtures";

  /** The app's tables with row counts. */
  const { Story } = defineMeta({ title: "Organisms/TablesList", component: TablesList, args: { onopen: () => {} }, render: narrow });
  type Args = Parameters<typeof TablesList>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-56"><TablesList {...args} /></div>{/snippet}

<Story name="Tables" args={{ tables: sqlTables }} />
<Story name="No tables" args={{ tables: [] }} />
