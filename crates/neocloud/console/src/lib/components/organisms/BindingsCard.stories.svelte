<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import BindingsCard from "./BindingsCard.svelte";
  import { bindings } from "$lib/data/mocks/fixtures";

  /** The resources this app may import. */
  const { Story } = defineMeta({ title: "Organisms/BindingsCard", component: BindingsCard, args: { app: "notes" }, render: narrow });
  type Args = Parameters<typeof BindingsCard>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-[28rem]"><BindingsCard {...args} /></div>{/snippet}

<Story name="Resource URIs and globs" args={{ bindings: [], allowlist: ["kv://desktop/registry", "ipc://*/tools_*"] }} />
<Story name="Historical bindings" args={{ bindings }} />
<Story name="None" args={{ bindings: [] }} />
