<script lang="ts">
  import { clock } from "$lib/format";
  import type { LogLine } from "$lib/types";

  /** One log line: time, level, node, message. */
  let { line }: { line: LogLine } = $props();
  const tone: Record<string, string> = { error: "text-red-500", warn: "text-amber-500", info: "text-sky-500", debug: "text-muted-foreground", trace: "text-muted-foreground" };
</script>

<div class="flex gap-3 rounded px-1 py-0.5 hover:bg-muted/50">
  <span class="shrink-0 text-muted-foreground">{clock(line.at)}</span>
  <span class="w-10 shrink-0 {tone[line.level] ?? ''}">{line.level}</span>
  <span class="shrink-0 text-muted-foreground">{line.node}</span>
  <span class="min-w-0 break-words whitespace-pre-wrap">{line.message}</span>
</div>
