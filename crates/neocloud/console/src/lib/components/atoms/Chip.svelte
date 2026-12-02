<script lang="ts">
  import type { Snippet } from "svelte";
  let { icon, children }: { icon: Snippet; children: Snippet } = $props();
</script>

<span class="inline-flex items-center gap-1 rounded-md bg-muted px-2 py-1 text-xs text-muted-foreground [&_svg]:size-3.5">
  {@render icon()}{@render children()}
</span>
