<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import * as Card from "$lib/components/ui/card";
  import SourceSummary from "./SourceSummary.svelte";
  import { catalog, heldCatalog } from "$lib/data/mocks/fixtures";

  /** Who an app's releases come from, and what is live. */
  const { Story } = defineMeta({ title: "Organisms/SourceSummary", component: SourceSummary, args: { view: catalog, hostLabel: "github.com" }, render: narrow });
  type Args = Parameters<typeof SourceSummary>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-[36rem]"><Card.Root><SourceSummary {...args} /></Card.Root></div>{/snippet}

<Story name="Update available" />
<Story name="Nothing live, no token" args={{ view: { ...catalog, token: false, who: null, update_available: false, releases: [], description: null } }} />
<Story name="Release needs approval" args={{ view: heldCatalog }} />
