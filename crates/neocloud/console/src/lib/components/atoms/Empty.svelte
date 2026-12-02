<script lang="ts">
  import type { Snippet } from "svelte";
  let { children }: { children: Snippet } = $props();
</script>

<p class="px-4 py-10 text-center text-sm text-muted-foreground">{@render children()}</p>
