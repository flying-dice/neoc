<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import ProjectGrid from "./ProjectGrid.svelte";
  import { projectViews } from "$lib/data/mocks/fixtures";

  /** The project cards, and only those: a loading, failed, empty or no-match state in their place. */
  const { Story } = defineMeta({
    title: "Organisms/ProjectGrid",
    component: ProjectGrid,
    args: { query: "" },
  });
</script>

<Story name="Projects" args={{ projects: projectViews }} />
<Story name="No projects yet" args={{ projects: [] }} />
<Story name="Loading" args={{ projects: undefined }} />
<Story name="Error" args={{ projects: undefined, error: "Postgres is unreachable" }} />
<Story name="Search with no match" args={{ projects: [], query: "zzz" }} />
