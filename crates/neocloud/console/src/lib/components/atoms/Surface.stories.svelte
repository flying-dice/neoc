<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Surface from "./Surface.svelte";

  /** A bordered, rounded region for tables and viewers. */
  const { Story } = defineMeta({ title: "Atoms/Surface", component: Surface });
</script>

<Story name="Default">
  {#snippet template()}<Surface class="p-6 text-sm">Anything inside a bordered card-coloured region.</Surface>{/snippet}
</Story>
