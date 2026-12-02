<script lang="ts">
  import { cn } from "$lib/utils";
  import LogoMark from "../atoms/LogoMark.svelte";
  import Wordmark from "../atoms/Wordmark.svelte";

  let { class: className = "", markClass = "" }: { class?: string; markClass?: string } = $props();
</script>

<span class={cn("inline-flex items-center gap-2", className)}>
  <LogoMark class={markClass} />
  <Wordmark class="text-lg" />
</span>
