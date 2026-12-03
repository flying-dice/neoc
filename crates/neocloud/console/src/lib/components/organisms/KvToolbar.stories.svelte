<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import KvToolbar from "./KvToolbar.svelte";

  /** The key-value page's header controls. */
  const { Story } = defineMeta({
    title: "Organisms/KvToolbar",
    component: KvToolbar,
    args: { onnamespace: () => {} },
    render: row,
  });
  type Args = Parameters<typeof KvToolbar>[1];
</script>

{#snippet row(args: Args)}<div class="flex flex-wrap items-center gap-2"><KvToolbar {...args} /></div>{/snippet}

<Story name="One namespace" args={{ namespaces: [""], namespace: "" }} />
<Story name="Several namespaces" args={{ namespaces: ["", "registry", "drafts"], namespace: "registry", prefix: "app:" }} />
