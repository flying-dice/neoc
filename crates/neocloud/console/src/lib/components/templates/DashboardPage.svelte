<script lang="ts">
  import type { Snippet } from "svelte";

  /** A page of stacked sections with no title row (the projects page). */
  let { children }: { children: Snippet } = $props();
</script>

<div class="flex flex-col gap-6 px-4 py-4 lg:px-6">{@render children()}</div>
