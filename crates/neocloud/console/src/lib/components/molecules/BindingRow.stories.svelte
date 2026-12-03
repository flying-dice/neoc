<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import BindingRow from "./BindingRow.svelte";
  import { bindings } from "$lib/data/mocks/fixtures";

  /** A binding: its local name and the resource it points at. */
  const { Story } = defineMeta({ title: "Molecules/BindingRow", component: BindingRow, args: { app: "notes" } });
</script>

<Story name="Another app's resource" args={{ binding: bindings[0]! }} />
<Story name="Own resource" args={{ binding: bindings[1]! }} />
