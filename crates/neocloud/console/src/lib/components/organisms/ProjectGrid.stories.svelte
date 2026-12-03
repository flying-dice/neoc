<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import ProjectGrid from "./ProjectGrid.svelte";
  import { kindViews, projectViews, templates } from "$lib/data/mocks/fixtures";
  import type { NewSource } from "$lib/types";

  /** The project cards, with the two "add" forms after them (hidden while searching). */
  const { Story } = defineMeta({
    title: "Organisms/ProjectGrid",
    component: ProjectGrid,
    args: { query: "", templates, kinds: kindViews, creating: false, adding: false, oncreate: () => {}, onadd: async (_: NewSource) => true },
  });
</script>

<Story name="Projects" args={{ projects: projectViews }} />
<Story name="No projects yet" args={{ projects: [] }} />
<Story name="Loading" args={{ projects: undefined }} />
<Story name="Error" args={{ projects: undefined, error: "Postgres is unreachable" }} />
<Story name="Search with no match" args={{ projects: [], query: "zzz" }} />
