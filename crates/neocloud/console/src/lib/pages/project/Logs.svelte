<script lang="ts">
  import { IconPlayerPause, IconPlayerPlay, IconTrash } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import * as ToggleGroup from "$lib/components/ui/toggle-group";
  import Page from "$lib/components/app/Page.svelte";
  import Surface from "$lib/components/app/Surface.svelte";
  import Failure from "$lib/components/app/Failure.svelte";
  import Empty from "$lib/components/app/Empty.svelte";
  import { api, message } from "$lib/api";
  import { clock } from "$lib/format";
  import type { LogLine } from "$lib/types";

  let { app }: { app: string } = $props();
  let lines = $state<LogLine[]>([]);
  let level = $state("all");
  let paused = $state(false);
  let failure = $state<string>();
  let after = 0;
  let box: HTMLDivElement | undefined = $state();

  $effect(() => {
    const target = app;
    const filter = level;
    lines = [];
    after = 0;
    let stopped = false;
    async function tick() {
      if (paused || stopped) return;
      try {
        const query = `after=${after}&limit=500${filter === "all" ? "" : `&level=${filter}`}`;
        const result = await api<{ lines: LogLine[] }>(`/api/apps/${target}/logs?${query}`);
        if (stopped || result.lines.length === 0) return;
        after = result.lines[result.lines.length - 1]!.id;
        const stick = box ? box.scrollHeight - box.scrollTop - box.clientHeight < 40 : true;
        lines = [...lines, ...result.lines].slice(-2000);
        failure = undefined;
        if (stick) queueMicrotask(() => box && (box.scrollTop = box.scrollHeight));
      } catch (e) { failure = message(e); }
    }
    void tick();
    const timer = setInterval(tick, 1200);
    return () => { stopped = true; clearInterval(timer); };
  });
  const tone: Record<string, string> = { error: "text-red-500", warn: "text-amber-500", info: "text-sky-500", debug: "text-muted-foreground", trace: "text-muted-foreground" };
</script>

<Page title="Logs" description="print, lib:log and handler errors from every node, newest at the bottom. Also on the terminal: neocloud logs {app} --follow.">
  {#snippet actions()}
    <ToggleGroup.Root type="single" variant="outline" size="sm" value={level} onValueChange={(v) => v && (level = v)}>
      {#each ["all", "error", "warn", "info"] as l (l)}<ToggleGroup.Item value={l}>{l}</ToggleGroup.Item>{/each}
    </ToggleGroup.Root>
    <Button size="sm" variant="outline" onclick={() => (paused = !paused)}>{#if paused}<IconPlayerPlay /> Resume{:else}<IconPlayerPause /> Pause{/if}</Button>
    <Button size="sm" variant="ghost" onclick={() => (lines = [])}><IconTrash /> Clear</Button>
  {/snippet}
  <Failure error={failure} />
  <Surface class="flex min-h-[28rem] flex-1 flex-col">
    {#if lines.length === 0}
      <Empty>Waiting for log lines…</Empty>
    {:else}
      <div bind:this={box} class="max-h-[calc(100vh-14rem)] flex-1 overflow-auto p-2 font-mono text-xs">
        {#each lines as line (line.id)}
          <div class="flex gap-3 rounded px-1 py-0.5 hover:bg-muted/50">
            <span class="shrink-0 text-muted-foreground">{clock(line.at)}</span>
            <span class="w-10 shrink-0 {tone[line.level] ?? ''}">{line.level}</span>
            <span class="shrink-0 text-muted-foreground">{line.node}</span>
            <span class="min-w-0 break-words whitespace-pre-wrap">{line.message}</span>
          </div>
        {/each}
      </div>
    {/if}
    <div class="flex items-center gap-2 border-t px-3 py-1.5 text-xs text-muted-foreground">
      <span class="size-1.5 rounded-full {paused ? 'bg-muted-foreground' : 'animate-pulse bg-emerald-500'}"></span>{paused ? "paused" : "live"}
      <Badge variant="secondary" class="ml-auto">{lines.length} lines</Badge>
    </div>
  </Surface>
</Page>
