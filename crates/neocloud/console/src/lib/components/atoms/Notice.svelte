<script lang="ts">
  import type { Snippet } from "svelte";

  /** A success message: what the last action did. */
  let { children }: { children: Snippet } = $props();
</script>

<p class="rounded-md border border-emerald-500/30 bg-emerald-500/5 px-3 py-2 text-sm text-emerald-700 dark:text-emerald-400">{@render children()}</p>
