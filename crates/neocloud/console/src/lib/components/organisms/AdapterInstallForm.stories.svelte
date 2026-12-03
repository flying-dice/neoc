<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import AdapterInstallForm from "./AdapterInstallForm.svelte";
  import type { NewAdapter } from "$lib/types";

  /** Install a telemetry adapter. */
  const { Story } = defineMeta({
    title: "Organisms/AdapterInstallForm",
    component: AdapterInstallForm,
    args: { oninstall: async (_: NewAdapter) => true },
  });
</script>

<Story name="Default" />
<Story name="Busy" args={{ busy: true }} />
