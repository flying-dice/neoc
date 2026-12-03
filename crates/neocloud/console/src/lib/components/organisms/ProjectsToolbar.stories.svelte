<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import ProjectsToolbar from "./ProjectsToolbar.svelte";

  /** The "Projects" heading with the count and a search box. */
  const { Story } = defineMeta({ title: "Organisms/ProjectsToolbar", component: ProjectsToolbar });
</script>

<Story name="With a count" args={{ count: 4, query: "" }} />
<Story name="Loading" args={{ count: undefined }} />
<Story name="Searching" args={{ count: 4, query: "not" }} />
