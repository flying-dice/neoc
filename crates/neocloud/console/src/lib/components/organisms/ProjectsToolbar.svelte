<script lang="ts">
  import { Badge } from "$lib/components/ui/badge";
  import SearchInput from "../molecules/SearchInput.svelte";

  /** The "Projects" heading with the count and a search box. */
  let { count, query = $bindable("") }: { count?: number; query?: string } = $props();
</script>

<div data-testid="projects-toolbar" class="flex flex-wrap items-center gap-3">
  <h2 class="text-lg font-semibold">Projects</h2>
  <Badge data-testid="projects-count" variant="secondary">{count ?? "…"}</Badge>
  <SearchInput testid="projects-search" bind:value={query} placeholder="Search projects" ariaLabel="Search projects" class="ml-auto w-full max-w-xs" />
</div>
