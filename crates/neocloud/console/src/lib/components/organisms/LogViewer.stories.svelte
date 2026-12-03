<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import LogViewer from "./LogViewer.svelte";
  import { logLines } from "$lib/data/mocks/fixtures";

  /** The log lines, newest at the bottom. */
  const { Story } = defineMeta({ title: "Organisms/LogViewer", component: LogViewer, render: wide });
  type Args = Parameters<typeof LogViewer>[1];
</script>

{#snippet wide(args: Args)}<div class="flex w-[56rem] flex-col"><LogViewer {...args} /></div>{/snippet}

<Story name="Live" args={{ lines: logLines, paused: false }} />
<Story name="Paused" args={{ lines: logLines, paused: true }} />
<Story name="Waiting for lines" args={{ lines: [], paused: false }} />
