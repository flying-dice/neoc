<script lang="ts">
  import type { Snippet } from "svelte";

  /** Cards side by side on wide screens: two or three columns (a card may span two with `xl:col-span-2`). */
  let { columns = 2, children, testid = "card-grid" }: { columns?: 2 | 3; children: Snippet; testid?: string } = $props();
</script>

<div data-testid={testid} class="grid gap-4 {columns === 3 ? 'xl:grid-cols-3' : 'xl:grid-cols-2'}">{@render children()}</div>
