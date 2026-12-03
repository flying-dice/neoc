<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import EndpointsCard from "./EndpointsCard.svelte";

  /** Where the app answers. */
  const { Story } = defineMeta({ title: "Organisms/EndpointsCard", component: EndpointsCard, args: { app: "notes", origin: "http://127.0.0.1:8788" } });
</script>

<Story name="Default" />
