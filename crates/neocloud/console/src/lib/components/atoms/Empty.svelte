<script lang="ts">
  import type { Snippet } from "svelte";
  let { children, testid = "empty" }: { children: Snippet; testid?: string } = $props();
</script>

<p data-testid={testid} class="px-4 py-10 text-center text-sm text-muted-foreground">{@render children()}</p>
