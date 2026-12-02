<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import ProjectChips from "./ProjectChips.svelte";
  import { projects } from "$lib/data/mocks/fixtures";

  /** What a project holds, as small chips; only what it has is shown. */
  const { Story } = defineMeta({ title: "Molecules/ProjectChips", component: ProjectChips });
</script>

<Story name="Full project" args={{ project: projects[0]! }} />
<Story name="Sparse project" args={{ project: projects[1]! }} />
<Story name="Nothing deployed" args={{ project: projects[2]! }} />
