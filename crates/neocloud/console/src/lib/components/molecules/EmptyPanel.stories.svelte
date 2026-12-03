<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import EmptyPanel from "./EmptyPanel.svelte";

  /** A bordered region holding only a centred message. */
  const { Story } = defineMeta({ title: "Molecules/EmptyPanel", component: EmptyPanel });
</script>

<Story name="Empty" args={{ message: "No revisions yet." }} />
<Story name="Loading" args={{ message: "Loading…" }} />
