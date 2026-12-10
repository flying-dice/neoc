<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import ProjectsToolbar from "./ProjectsToolbar.svelte";
  import AddProjectDialog from "./AddProjectDialog.svelte";
  import { kindViews, templates } from "$lib/data/mocks/fixtures";
  import type { NewSource } from "$lib/types";

  /** The "Projects" heading with the count, a search box and, at the top right, Add project. */
  const { Story } = defineMeta({ title: "Organisms/ProjectsToolbar", component: ProjectsToolbar });
</script>

<Story name="With a count" args={{ count: 4, query: "" }} />
<Story name="Loading" args={{ count: undefined }} />
<Story name="Searching" args={{ count: 4, query: "not" }} />
<Story name="With Add project" args={{ count: 4, query: "" }}>
  {#snippet template(args)}
    <ProjectsToolbar {...args}>
      {#snippet actions()}<AddProjectDialog {templates} kinds={kindViews} oncreate={() => {}} onadd={async (_: NewSource) => false} />{/snippet}
    </ProjectsToolbar>
  {/snippet}
</Story>
