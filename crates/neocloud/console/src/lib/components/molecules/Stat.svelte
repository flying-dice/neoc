<script lang="ts">
  import type { Snippet } from "svelte";

  /** A small label over its value. */
  let { label, children }: { label: string; children: Snippet } = $props();
</script>

<div><div class="text-muted-foreground">{label}</div>{@render children()}</div>
