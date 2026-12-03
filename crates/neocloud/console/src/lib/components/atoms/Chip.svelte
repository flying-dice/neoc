<script lang="ts">
  import type { Snippet } from "svelte";
  let { icon, children, testid = "chip" }: { icon: Snippet; children: Snippet; testid?: string } = $props();
</script>

<span data-testid={testid} class="inline-flex items-center gap-1 rounded-md bg-muted px-2 py-1 text-xs text-muted-foreground [&_svg]:size-3.5">
  {@render icon()}{@render children()}
</span>
