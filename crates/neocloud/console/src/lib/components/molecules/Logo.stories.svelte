<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Logo from "./Logo.svelte";

  /** The mark and the wordmark side by side. */
  const { Story } = defineMeta({ title: "Molecules/Logo", component: Logo });
</script>

<Story name="Sidebar size" args={{ markClass: "size-9" }} />
<Story name="Default" />
