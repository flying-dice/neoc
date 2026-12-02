<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import LogRow from "./LogRow.svelte";
  import { logLines } from "$lib/data/mocks/fixtures";

  /** One log line: time, level, node, message. */
  const { Story } = defineMeta({
    title: "Molecules/LogRow",
    component: LogRow,
    render: mono,
  });
</script>

{#snippet mono(args: { line: (typeof logLines)[number] })}
  <div class="font-mono text-xs"><LogRow {...args} /></div>
{/snippet}

<Story name="Info" args={{ line: logLines[0]! }} />
<Story name="Warning" args={{ line: logLines[2]! }} />
<Story name="Error" args={{ line: logLines[3]! }} />
<Story name="Debug" args={{ line: logLines[4]! }} />
