<script lang="ts" module>
  export type Tone = "ok" | "idle" | "danger" | "onDanger" | "error" | "info" | "warn" | "busy";
</script>

<script lang="ts">
  import { cn } from "$lib/utils";

  /** The small coloured dot before a status word. */
  let { tone = "idle", class: className = "", testid = "status-dot" }: { tone?: Tone; class?: string; testid?: string } = $props();
  const colour: Record<Tone, string> = {
    ok: "bg-emerald-500", idle: "bg-muted-foreground", danger: "bg-destructive", onDanger: "bg-white", error: "bg-red-500",
    info: "bg-sky-500", warn: "bg-amber-500", busy: "bg-violet-500 animate-pulse",
  };
</script>

<span data-testid={testid} data-tone={tone} class={cn("size-1.5 rounded-full", colour[tone], className)}></span>
