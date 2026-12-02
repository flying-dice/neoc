<script lang="ts">
  import { Badge } from "$lib/components/ui/badge";
  import SearchInput from "../molecules/SearchInput.svelte";

  /** The "Projects" heading with the count and a search box. */
  let { count, query = $bindable("") }: { count?: number; query?: string } = $props();
</script>

<div class="flex flex-wrap items-center gap-3">
  <h2 class="text-lg font-semibold">Projects</h2>
  <Badge variant="secondary">{count ?? "…"}</Badge>
  <SearchInput bind:value={query} placeholder="Search projects" ariaLabel="Search projects" class="ml-auto w-full max-w-xs" />
</div>
