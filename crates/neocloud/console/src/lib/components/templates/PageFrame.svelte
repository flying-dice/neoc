<script lang="ts">
  import type { Snippet } from "svelte";
  import { cn } from "$lib/utils";

  import Failure from "../atoms/Failure.svelte";
  import Notice from "../atoms/Notice.svelte";

  /** The frame every project page shares: a title row, the page's error and notice, then its own content. */
  let { title, description, actions, error, notice, children, class: className = "" }: {
    title: string;
    description?: Snippet | string;
    actions?: Snippet;
    /** What went wrong, shown above the content. */
    error?: string | null;
    /** What the last action did, shown above the content. */
    notice?: string | null;
    children: Snippet;
    class?: string;
  } = $props();
</script>

<div class={cn("flex min-h-0 flex-1 flex-col gap-4 px-4 py-4 lg:px-6", className)}>
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div class="min-w-0 space-y-1">
      <h2 class="truncate text-xl font-semibold tracking-tight">{title}</h2>
      {#if typeof description === "string"}
        <p class="max-w-3xl text-sm text-muted-foreground">{description}</p>
      {:else if description}
        <p class="max-w-3xl text-sm text-muted-foreground">{@render description()}</p>
      {/if}
    </div>
    {#if actions}<div class="flex flex-wrap items-center gap-2">{@render actions()}</div>{/if}
  </div>
  <Failure {error} />
  {#if notice}<Notice>{notice}</Notice>{/if}
  {@render children()}
</div>
