<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import ReleasesCard from "./ReleasesCard.svelte";
  import { catalog, catalogRows, heldRows } from "$lib/data/mocks/fixtures";

  /** The source's releases, with Preview and Deploy. */
  const { Story } = defineMeta({
    title: "Organisms/ReleasesCard",
    component: ReleasesCard,
    parameters: { layout: "fullscreen" },
    args: { app: catalog.app, sourceTitle: catalog.source_title, releases: catalogRows, ondeploy: () => {}, onaccept: () => {} },
    render: padded,
  });
  type Args = Parameters<typeof ReleasesCard>[1];
</script>

{#snippet padded(args: Args)}<div class="p-4"><ReleasesCard {...args} /></div>{/snippet}

<Story name="Every status" />
<Story name="Deploying" args={{ busy: { kind: "deploy", tag: "v1.5.0-rc.1" } }} />
<Story name="No releases" args={{ releases: [] }} />
<Story name="Held for approval" args={{ releases: heldRows }} />
<Story name="Accepting" args={{ releases: heldRows, busy: { kind: "accept", tag: "v1.5.0-rc.1" } }} />
