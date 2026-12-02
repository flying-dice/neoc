<script lang="ts">
  import { IconPlayerPlay } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import * as Table from "$lib/components/ui/table";
  import Empty from "../atoms/Empty.svelte";
  import Failure from "../atoms/Failure.svelte";
  import Surface from "../atoms/Surface.svelte";
  import { plural } from "$lib/format";
  import type { Row } from "$lib/types";

  /** A statement box with a Run button (⌘↵), what the run reported, and the rows it returned. */
  let { statement = $bindable(""), busy, rows, affected, ms, failure, onrun }: {
    statement?: string;
    busy: boolean;
    /** The last result's rows; null when it returned none (or nothing has run). */
    rows: Row[] | null;
    affected: number | null;
    ms: number;
    failure?: string;
    onrun: () => void;
  } = $props();

  const columns = $derived(rows && rows.length ? Object.keys(rows[0]!) : []);
  const cell = (value: unknown) => (value === null ? "null" : typeof value === "object" ? JSON.stringify(value) : String(value));
</script>

<div class="flex min-w-0 flex-col gap-3">
  <Surface>
    <textarea bind:value={statement} spellcheck="false" aria-label="SQL"
      onkeydown={(e) => { if ((e.metaKey || e.ctrlKey) && e.key === "Enter") { e.preventDefault(); onrun(); } }}
      class="block min-h-32 w-full resize-y bg-transparent p-3 font-mono text-[13px] outline-none"></textarea>
    <div class="flex items-center gap-2 border-t px-3 py-2">
      <Button size="sm" disabled={busy} onclick={onrun}><IconPlayerPlay /> Run</Button>
      {#if rows}<Badge variant="secondary">{plural(rows.length, "row")}</Badge>{/if}
      {#if affected !== null}<Badge variant="secondary">{affected} affected</Badge>{/if}
      {#if ms}<span class="text-xs text-muted-foreground">{ms} ms</span>{/if}
    </div>
  </Surface>
  <Failure error={failure} />
  {#if rows}
    <Surface class="overflow-auto">
      {#if rows.length === 0}
        <Empty>No rows.</Empty>
      {:else}
        <Table.Root>
          <Table.Header><Table.Row>{#each columns as column (column)}<Table.Head class="font-mono text-xs">{column}</Table.Head>{/each}</Table.Row></Table.Header>
          <Table.Body>
            {#each rows as row, i (i)}
              <Table.Row>{#each columns as column (column)}<Table.Cell class="max-w-80 truncate font-mono text-xs">{cell(row[column])}</Table.Cell>{/each}</Table.Row>
            {/each}
          </Table.Body>
        </Table.Root>
      {/if}
    </Surface>
  {/if}
</div>
