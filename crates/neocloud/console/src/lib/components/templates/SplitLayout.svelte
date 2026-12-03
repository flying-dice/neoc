<script lang="ts">
  import type { Snippet } from "svelte";

  /** A narrow list beside a wide main area: the file editor, the SQL console. */
  let { sidebar, children, width = "16rem", tall = false, testid = "split-layout" }: {
    sidebar: Snippet;
    children: Snippet;
    width?: "14rem" | "16rem";
    /** Reserve editor height even while empty. */
    tall?: boolean;
    testid?: string;
  } = $props();
</script>

<div data-testid={testid} class="grid flex-1 gap-4 {tall ? 'min-h-[32rem]' : ''} {width === '16rem' ? 'lg:grid-cols-[16rem_1fr]' : 'lg:grid-cols-[14rem_1fr]'}">
  {@render sidebar()}
  {@render children()}
</div>
