<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import LogsToolbar from "./LogsToolbar.svelte";

  /** The logs page's header controls. */
  const { Story } = defineMeta({
    title: "Organisms/LogsToolbar",
    component: LogsToolbar,
    args: { onlevel: () => {}, ontogglepause: () => {}, onclear: () => {} },
    render: row,
  });
  type Args = Parameters<typeof LogsToolbar>[1];
</script>

{#snippet row(args: Args)}<div class="flex flex-wrap items-center gap-2"><LogsToolbar {...args} /></div>{/snippet}

<Story name="Live" args={{ level: "all", paused: false }} />
<Story name="Paused, errors only" args={{ level: "error", paused: true }} />
