<script lang="ts">
  import type { Snippet } from "svelte";
  import { Badge } from "$lib/components/ui/badge";
  import SearchInput from "../molecules/SearchInput.svelte";

  /** The "Projects" heading with the count, a search box and, at the top right, the page's actions (Add project). */
  let { count, query = $bindable(""), actions }: { count?: number; query?: string; actions?: Snippet } = $props();
</script>

<div data-testid="projects-toolbar" class="flex flex-wrap items-center gap-3">
  <h2 class="text-lg font-semibold">Projects</h2>
  <Badge data-testid="projects-count" variant="secondary">{count ?? "…"}</Badge>
  <div class="ml-auto flex w-full items-center gap-2 sm:w-auto">
    <SearchInput testid="projects-search" bind:value={query} placeholder="Search projects" ariaLabel="Search projects" class="min-w-0 flex-1 sm:w-64 sm:flex-none" />
    {#if actions}<div data-testid="projects-toolbar-actions" class="flex shrink-0 items-center gap-2">{@render actions()}</div>{/if}
  </div>
</div>
