<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import SettingsDialog from "./SettingsDialog.svelte";
  import { settings } from "$lib/data/mocks/fixtures";

  /** Appearance preferences: theme, accent colour, corner radius. Click the gear to open it. */
  const { Story } = defineMeta({
    title: "Organisms/SettingsDialog",
    component: SettingsDialog,
    args: { settings, onchange: () => {}, onreset: () => {} },
  });
</script>

<Story name="Default" />
<Story name="Dark with an accent" args={{ settings: { mode: "dark", accent: "#7c3aed", radius: 1 } }} />
