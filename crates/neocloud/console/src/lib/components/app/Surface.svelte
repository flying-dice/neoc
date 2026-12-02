<script lang="ts">
  import type { Snippet } from "svelte";
  import { cn } from "$lib/utils";

  /** A bordered region for tables and viewers. */
  let { children, class: className = "" }: { children: Snippet; class?: string } = $props();
</script>

<div class={cn("overflow-hidden rounded-lg border bg-card", className)}>{@render children()}</div>
