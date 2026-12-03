<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Wordmark from "./Wordmark.svelte";

  /** "NeoCloud" with the gradient on "Cloud". */
  const { Story } = defineMeta({ title: "Atoms/Wordmark", component: Wordmark });
</script>

<Story name="Default" args={{ class: "text-lg" }} />
<Story name="Large" args={{ class: "text-4xl" }} />
