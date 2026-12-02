<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import KvTable from "./KvTable.svelte";
  import { kvEntries } from "$lib/data/mocks/fixtures";

  /** The keys of a namespace. */
  const { Story } = defineMeta({ title: "Organisms/KvTable", component: KvTable, args: { ontoggle: () => {} } });
</script>

<Story name="Keys" args={{ entries: kvEntries }} />
<Story name="A row open" args={{ entries: kvEntries, open: "note:1" }} />
<Story name="Loading" args={{ entries: [], loading: true }} />
<Story name="No keys" args={{ entries: [] }} />
<Story name="Nothing under the prefix" args={{ entries: [], prefix: "zzz" }} />
