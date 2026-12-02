<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import ModuleRow from "./ModuleRow.svelte";
  import type { ModuleView } from "$lib/types";

  /** A listed module: name, summary, "requested by the app", and the control that removes it (or grants it while only requested). */
  const { Story } = defineMeta({
    title: "Molecules/ModuleRow",
    component: ModuleRow,
    args: { ongrant: () => {}, onrevoke: () => {} },
    render: list,
  });
  const kv: ModuleView = { module: "neocloud:kv", kind: "platform", summary: "Key-value storage in the app's own and bound namespaces", on: true, requested: false };
  type Args = { module: ModuleView; disabled?: boolean; ongrant: () => void; onrevoke: () => void };
</script>

{#snippet list(args: Args)}<ul class="w-[34rem]"><ModuleRow {...args} /></ul>{/snippet}

<Story name="Granted" args={{ module: kv }} />
<Story name="Requested and granted" args={{ module: { ...kv, requested: true } }} />
<Story name="Requested, waiting for a grant" args={{ module: { ...kv, on: false, requested: true } }} />
<Story name="Disabled while saving" args={{ module: kv, disabled: true }} />
