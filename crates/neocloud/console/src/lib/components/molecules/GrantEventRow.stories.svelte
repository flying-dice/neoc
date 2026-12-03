<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import GrantEventRow from "./GrantEventRow.svelte";
  import type { GrantEvent } from "$lib/types";

  /** One change to an app's modules, with who or what made it. */
  const { Story } = defineMeta({ title: "Molecules/GrantEventRow", component: GrantEventRow, render: list });
  const at = Math.floor(Date.now() / 1000) - 600;
  const granted: GrantEvent = { module: "neocloud:kv", action: "granted", by: "console", at };
  type Args = { event: GrantEvent };
</script>

{#snippet list(args: Args)}<ul class="w-[34rem]"><GrantEventRow {...args} /></ul>{/snippet}

<Story name="Granted from the console" args={{ event: granted }} />
<Story name="Revoked by an agent" args={{ event: { ...granted, action: "revoked", by: "mcp" } }} />
<Story name="Accepted with a release" args={{ event: { ...granted, by: "install" } }} />
