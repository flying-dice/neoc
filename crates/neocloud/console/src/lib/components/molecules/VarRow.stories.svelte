<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import VarRow from "./VarRow.svelte";

  /** An environment variable: name and value inputs and a remove button. */
  const { Story } = defineMeta({
    title: "Molecules/VarRow",
    component: VarRow,
    args: { onname: () => {}, onvalue: () => {}, onremove: () => {} },
  });
</script>

<Story name="Filled" args={{ name: "GREETING", value: "hello" }} />
<Story name="New (empty)" args={{ name: "", value: "" }} />
