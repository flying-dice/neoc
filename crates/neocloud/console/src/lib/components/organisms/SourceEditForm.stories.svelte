<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import SourceEditForm from "./SourceEditForm.svelte";
  import { catalog, githubHints } from "$lib/data/mocks/fixtures";

  /** Change where an app's releases come from. */
  const { Story } = defineMeta({
    title: "Organisms/SourceEditForm",
    component: SourceEditForm,
    args: { host: catalog.host, location: catalog.location, tokenStored: catalog.token, hints: githubHints, onsave: async () => true, oncancel: () => {} },
    render: narrow,
  });
  type Args = Parameters<typeof SourceEditForm>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-[32rem]"><SourceEditForm {...args} /></div>{/snippet}

<Story name="Token stored" />
<Story name="No token" args={{ tokenStored: false }} />
<Story name="Checking" args={{ busy: true, saving: true }} />
