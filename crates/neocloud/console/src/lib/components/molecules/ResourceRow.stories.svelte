<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import ResourceRow from "./ResourceRow.svelte";
  import { resources } from "$lib/data/mocks/fixtures";

  /** A resource an app owns and who it is shared with. */
  const { Story } = defineMeta({ title: "Molecules/ResourceRow", component: ResourceRow });
</script>

<Story name="Private" args={{ entry: resources.find((r) => r.name === "drafts")! }} />
<Story name="Shared with everyone, read-only" args={{ entry: resources.find((r) => r.name === "registry")! }} />
<Story name="Shared with some apps" args={{ entry: resources.find((r) => r.name === "archive")! }} />
