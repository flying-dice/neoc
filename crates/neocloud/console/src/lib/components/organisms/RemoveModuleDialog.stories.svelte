<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import RemoveModuleDialog from "./RemoveModuleDialog.svelte";

  /** The confirmation before a module is taken from an app: names both, and says what stops working. */
  const { Story } = defineMeta({
    title: "Organisms/RemoveModuleDialog",
    component: RemoveModuleDialog,
    parameters: { layout: "fullscreen" },
    args: { open: true, app: "notes", module: "neocloud:kv", summary: "Key-value storage in the app's own and bound namespaces", onconfirm: () => {} },
  });
</script>

<Story name="Confirming" />
<Story name="Without a summary" args={{ module: "@neoc/json", summary: "" }} />
