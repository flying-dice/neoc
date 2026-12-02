<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import AssetSetting from "./AssetSetting.svelte";
  import { catalog } from "$lib/data/mocks/fixtures";

  /** Which archive of a release the app takes. */
  const { Story } = defineMeta({ title: "Organisms/AssetSetting", component: AssetSetting, args: { asset: catalog.asset, onsave: async () => {} }, render: narrow });
  type Args = Parameters<typeof AssetSetting>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-[32rem]"><AssetSetting {...args} /></div>{/snippet}

<Story name="Saved pattern" />
<Story name="No pattern" args={{ asset: "" }} />
<Story name="Waiting" args={{ disabled: true }} />
