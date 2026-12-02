<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import SqlConsole from "./SqlConsole.svelte";
  import { sqlRows } from "$lib/data/mocks/fixtures";

  /** A statement box, what the run reported, and its rows. */
  const { Story } = defineMeta({
    title: "Organisms/SqlConsole",
    component: SqlConsole,
    args: { statement: "select * from notes limit 100", busy: false, rows: null, affected: null, ms: 0, onrun: () => {} },
    render: wide,
  });
  type Args = Parameters<typeof SqlConsole>[1];
</script>

{#snippet wide(args: Args)}<div class="w-[48rem]"><SqlConsole {...args} /></div>{/snippet}

<Story name="Not run yet" />
<Story name="Rows" args={{ rows: sqlRows, ms: 12 }} />
<Story name="No rows" args={{ rows: [], ms: 4 }} />
<Story name="Rows affected" args={{ rows: null, affected: 3, ms: 7 }} />
<Story name="Running" args={{ busy: true }} />
<Story name="Error" args={{ failure: 'relation "nope" does not exist' }} />
