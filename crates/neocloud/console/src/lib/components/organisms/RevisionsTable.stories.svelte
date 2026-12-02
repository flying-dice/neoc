<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import RevisionsTable from "./RevisionsTable.svelte";
  import { revisions } from "$lib/data/mocks/fixtures";

  /** Every revision of an app. */
  const { Story } = defineMeta({ title: "Organisms/RevisionsTable", component: RevisionsTable, args: { app: "notes", onrollback: () => {} } });
</script>

<Story name="Revisions" args={{ revisions }} />
<Story name="Switching" args={{ revisions, busy: "41b7d0e9aa13" }} />
<Story name="Loading" args={{ revisions: [], loading: true }} />
<Story name="No revisions" args={{ revisions: [] }} />
