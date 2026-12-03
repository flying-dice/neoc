<script lang="ts">
  import type { Snippet } from "svelte";
  import { cn } from "$lib/utils";

  /** A bordered region for tables and viewers. */
  let { children, class: className = "", testid = "surface" }: { children: Snippet; class?: string; testid?: string } = $props();
</script>

<div data-testid={testid} class={cn("overflow-hidden rounded-lg border bg-card", className)}>{@render children()}</div>
