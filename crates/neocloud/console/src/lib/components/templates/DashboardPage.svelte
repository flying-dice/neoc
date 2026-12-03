<script lang="ts">
  import type { Snippet } from "svelte";

  /** A page of stacked sections with no title row (the projects page). */
  let { children, testid = "dashboard-page" }: { children: Snippet; testid?: string } = $props();
</script>

<div data-testid={testid} class="flex flex-col gap-6 px-4 py-4 lg:px-6">{@render children()}</div>
