<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import SearchInput from "./SearchInput.svelte";

  /** A text input with a magnifier. */
  const { Story } = defineMeta({ title: "Molecules/SearchInput", component: SearchInput, args: { class: "w-72" } });
</script>

<Story name="Empty" args={{ placeholder: "Search projects", value: "" }} />
<Story name="With text" args={{ placeholder: "key prefix", value: "note:", inputClass: "font-mono text-xs" }} />
