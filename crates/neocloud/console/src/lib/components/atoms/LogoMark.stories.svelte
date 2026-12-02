<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import LogoMark from "./LogoMark.svelte";

  /** NeoCloud's mark: an armoured cloud with a spark and two speed stripes. */
  const { Story } = defineMeta({ title: "Atoms/LogoMark", component: LogoMark });
</script>

<Story name="Default" />
<Story name="Large" args={{ class: "size-24" }} />
