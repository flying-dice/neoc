<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import AddModuleDialog from "./AddModuleDialog.svelte";
  import { allGranted, somePending } from "$lib/data/mocks/fixtures";
  import { availableGroups, effectiveGranted, moduleGroups } from "$lib/data/grants";
  import type { Grants } from "$lib/types";

  const groups = (g: Grants) => availableGroups(moduleGroups(g.offered, g.declared, effectiveGranted(g.granted, {})));

  /** Search the modules not yet listed, grouped by kind. Arrows move, Enter adds and closes, Escape closes. */
  const { Story } = defineMeta({
    title: "Organisms/AddModuleDialog",
    component: AddModuleDialog,
    parameters: { layout: "fullscreen" },
    args: { open: true, groups: groups(somePending), onadd: () => {} },
  });
</script>

<Story name="Open" />
<Story name="Searching with results" args={{ query: "hash" }} />
<Story name="Native group" args={{ query: "native" }} />
<Story name="No results" args={{ query: "zzz" }} />
<Story name="Everything added" args={{ groups: groups({ ...allGranted, granted: allGranted.offered.map((m) => m.module) }) }} />
