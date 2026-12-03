<script lang="ts">
  import { cn } from "$lib/utils";
  import LogoMark from "../atoms/LogoMark.svelte";
  import Wordmark from "../atoms/Wordmark.svelte";

  let { class: className = "", markClass = "", testid = "logo" }: { class?: string; markClass?: string; testid?: string } = $props();
</script>

<span data-testid={testid} class={cn("inline-flex items-center gap-2", className)}>
  <LogoMark class={markClass} testid="{testid}-mark" />
  <Wordmark class="text-lg" testid="{testid}-wordmark" />
</span>
