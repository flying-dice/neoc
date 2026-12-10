<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import NewProjectForm from "./NewProjectForm.svelte";
  import { templates } from "$lib/data/mocks/fixtures";

  /** The Add project dialog's form for a template: a name and a template. */
  const { Story } = defineMeta({
    title: "Organisms/NewProjectForm",
    component: NewProjectForm,
    args: { templates, oncreate: () => {}, onback: () => {}, oncancel: () => {} },
    render: narrow,
  });
  type Args = Parameters<typeof NewProjectForm>[1];
</script>

{#snippet narrow(args: Args)}
  <div class="w-[28rem]"><NewProjectForm {...args} /></div>
{/snippet}

<Story name="Default" />
<Story name="Creating" args={{ creating: true }} />
<Story name="Failed" args={{ failure: "there is already an app called notes" }} />
