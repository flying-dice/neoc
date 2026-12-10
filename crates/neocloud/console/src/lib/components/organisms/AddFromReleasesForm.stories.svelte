<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import AddFromReleasesForm from "./AddFromReleasesForm.svelte";
  import { kindViews } from "$lib/data/mocks/fixtures";
  import type { NewSource } from "$lib/types";

  /** The Add project dialog's form for one release host (GitHub or GitLab, public or self-hosted). */
  const { Story } = defineMeta({
    title: "Organisms/AddFromReleasesForm",
    component: AddFromReleasesForm,
    args: { kind: kindViews[0], onadd: async (_: NewSource) => true, onback: () => {}, oncancel: () => {} },
    render: narrow,
  });
  type Args = Parameters<typeof AddFromReleasesForm>[1];
</script>

{#snippet narrow(args: Args)}
  <div class="w-[28rem]"><AddFromReleasesForm {...args} /></div>
{/snippet}

<Story name="GitHub Releases" />
<Story name="GitLab Releases" args={{ kind: kindViews[1] }} />
<Story name="Adding" args={{ adding: true }} />
<Story name="Failed" args={{ failure: "401 from api.github.com: bad credentials" }} />
<Story name="Without Back or Cancel" args={{ onback: undefined, oncancel: undefined }} />
