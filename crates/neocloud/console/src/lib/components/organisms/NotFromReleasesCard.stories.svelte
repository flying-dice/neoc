<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import NotFromReleasesCard from "./NotFromReleasesCard.svelte";

  /** Shown on the releases page of an app that is not in the catalog. */
  const { Story } = defineMeta({ title: "Organisms/NotFromReleasesCard", component: NotFromReleasesCard });
</script>

<Story name="Default" />
