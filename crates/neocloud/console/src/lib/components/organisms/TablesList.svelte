<script lang="ts">
  import { IconTable } from "@tabler/icons-svelte-runes";
  import Surface from "../atoms/Surface.svelte";
  import type { SqlTable } from "$lib/types";

  /** The app's tables with their row counts; a click opens one. */
  let { tables, onopen }: { tables: SqlTable[]; onopen: (name: string) => void } = $props();
</script>

<Surface class="p-1">
  <p class="px-2 py-1.5 text-xs font-medium text-muted-foreground">Tables</p>
  {#each tables as table (table.name)}
    <button type="button" class="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm hover:bg-muted" onclick={() => onopen(table.name)}>
      <IconTable class="size-4 text-muted-foreground" /><span class="truncate font-mono text-xs">{table.name}</span>
      <span class="ml-auto text-[10px] text-muted-foreground">{table.rows}</span>
    </button>
  {/each}
  {#if tables.length === 0}<p class="px-2 py-1.5 text-xs text-muted-foreground">No tables yet.</p>{/if}
</Surface>
