<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import AdaptersTable from "./AdaptersTable.svelte";
  import { adapters } from "$lib/data/mocks/fixtures";

  /** The installed adapters. */
  const { Story } = defineMeta({
    title: "Organisms/AdaptersTable",
    component: AdaptersTable,
    args: { ontoggle: () => {}, onremove: () => {} },
  });
</script>

<Story name="Installed" args={{ adapters }} />
<Story name="Busy" args={{ adapters, busy: true }} />
<Story name="None installed" args={{ adapters: [] }} />
