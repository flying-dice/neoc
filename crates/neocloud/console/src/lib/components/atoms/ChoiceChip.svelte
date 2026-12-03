<script lang="ts">
  import type { Snippet } from "svelte";
  import { cn } from "$lib/utils";

  /** One option of a radio group, drawn as a small bordered pill. */
  let { selected, onclick, mono = false, class: className = "", testid = "choice-chip", children }: {
    selected: boolean;
    onclick: () => void;
    mono?: boolean;
    class?: string;
    testid?: string;
    children: Snippet;
  } = $props();
</script>

<button type="button" role="radio" data-testid={testid} aria-checked={selected} {onclick}
  class={cn("rounded-md border px-2 py-1 text-xs transition", mono && "font-mono", selected ? "border-primary bg-primary/10 text-foreground" : "text-muted-foreground hover:bg-muted", className)}>{@render children()}</button>
