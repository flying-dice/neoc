<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import AddFromReleasesForm from "./AddFromReleasesForm.svelte";
  import { kindViews } from "$lib/data/mocks/fixtures";
  import type { NewSource } from "$lib/types";

  /** The dashed "Add from releases" card. */
  const { Story } = defineMeta({
    title: "Organisms/AddFromReleasesForm",
    component: AddFromReleasesForm,
    args: { kinds: kindViews, onadd: async (_: NewSource) => true },
    render: narrow,
  });
  type Args = Parameters<typeof AddFromReleasesForm>[1];
</script>

{#snippet narrow(args: Args)}
  <div class="w-96"><AddFromReleasesForm {...args} /></div>
{/snippet}

<Story name="Default" />
<Story name="Adding" args={{ adding: true }} />
<Story name="Failed" args={{ failure: "401 from api.github.com: bad credentials" }} />
