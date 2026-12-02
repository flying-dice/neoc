<script lang="ts">
  import { Badge } from "$lib/components/ui/badge";
  import Empty from "../atoms/Empty.svelte";
  import StatusDot from "../atoms/StatusDot.svelte";
  import Surface from "../atoms/Surface.svelte";
  import LogRow from "../molecules/LogRow.svelte";
  import type { LogLine } from "$lib/types";

  /** The log lines, newest at the bottom; it follows the end while the reader is at the end. */
  let { lines, paused }: { lines: LogLine[]; paused: boolean } = $props();

  let box: HTMLDivElement | undefined = $state();
  let stick = true;
  // before the new lines are drawn: is the reader at the bottom?
  $effect.pre(() => {
    void lines;
    stick = box ? box.scrollHeight - box.scrollTop - box.clientHeight < 40 : true;
  });
  $effect(() => {
    void lines;
    if (stick && box) box.scrollTop = box.scrollHeight;
  });
</script>

<Surface class="flex min-h-[28rem] flex-1 flex-col">
  {#if lines.length === 0}
    <Empty>Waiting for log lines…</Empty>
  {:else}
    <div bind:this={box} class="max-h-[calc(100vh-14rem)] flex-1 overflow-auto p-2 font-mono text-xs">
      {#each lines as line (line.id)}
        <LogRow {line} />
      {/each}
    </div>
  {/if}
  <div class="flex items-center gap-2 border-t px-3 py-1.5 text-xs text-muted-foreground">
    <StatusDot tone={paused ? "idle" : "ok"} class={paused ? "" : "animate-pulse"} />{paused ? "paused" : "live"}
    <Badge variant="secondary" class="ml-auto">{lines.length} lines</Badge>
  </div>
</Surface>
