<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import NewProjectForm from "./NewProjectForm.svelte";
  import { templates } from "$lib/data/mocks/fixtures";

  /** The dashed "New project" card. */
  const { Story } = defineMeta({
    title: "Organisms/NewProjectForm",
    component: NewProjectForm,
    args: { templates, oncreate: () => {} },
    render: narrow,
  });
</script>

{#snippet narrow(args: { templates: string[]; creating?: boolean; failure?: string; oncreate: (n: string, t: string) => void })}
  <div class="w-96"><NewProjectForm {...args} /></div>
{/snippet}

<Story name="Default" />
<Story name="Creating" args={{ creating: true }} />
<Story name="Failed" args={{ failure: "project names are lowercase letters, digits and dashes" }} />
