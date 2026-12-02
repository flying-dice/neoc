<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import CopyField from "./CopyField.svelte";

  /** A line of code with a copy button. */
  const { Story } = defineMeta({ title: "Molecules/CopyField", component: CopyField, args: { label: "Copy" } });
</script>

<Story name="Plain" args={{ text: "http://127.0.0.1:8788/apps/notes/" }} />
<Story name="Masked secret" args={{ text: "https://node/api/webhooks/notes/abcdef0123456789", display: "https://node/api/webhooks/notes/abcdef••••••••••••" }} />
