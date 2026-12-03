<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Notice from "./Notice.svelte";

  /** A success line in green: what the last action did. */
  const { Story } = defineMeta({ title: "Atoms/Notice", component: Notice });
</script>

<Story name="Success">{#snippet template()}<Notice>Live on every node as 9f3a21c7b8d4.</Notice>{/snippet}</Story>
