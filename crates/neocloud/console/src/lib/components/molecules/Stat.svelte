<script lang="ts">
  import type { Snippet } from "svelte";

  /** A small label over its value. */
  let { label, children, testid = "stat" }: { label: string; children: Snippet; testid?: string } = $props();
</script>

<div data-testid={testid}><div class="text-muted-foreground">{label}</div>{@render children()}</div>
