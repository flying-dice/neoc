<script lang="ts">
  import { cn } from "$lib/utils";
  let { class: className = "", testid = "wordmark" }: { class?: string; testid?: string } = $props();
</script>

<span data-testid={testid} class={cn("font-black tracking-tight", className)}>Neo<span class="bg-gradient-to-r from-orange-400 to-fuchsia-500 bg-clip-text text-transparent">Cloud</span></span>
