<script lang="ts">
  import * as Table from "$lib/components/ui/table";
  import Empty from "../atoms/Empty.svelte";
  import Surface from "../atoms/Surface.svelte";
  import type { KvEntry } from "$lib/types";

  /** The keys of a namespace; a click opens a row to show the whole value. */
  let { entries, loading = false, prefix = "", open, ontoggle }: {
    entries: KvEntry[];
    loading?: boolean;
    prefix?: string;
    /** The key whose row is open. */
    open?: string;
    ontoggle: (key: string) => void;
  } = $props();
  const show = (value: unknown, full: boolean) => (full ? JSON.stringify(value, null, 2) : JSON.stringify(value));
</script>

<Surface testid="kv-table">
  {#if entries.length === 0}
    <Empty testid="kv-empty">{loading ? "Loading…" : prefix ? `No keys start with “${prefix}”.` : "No keys yet."}</Empty>
  {:else}
    <Table.Root>
      <Table.Header><Table.Row><Table.Head class="w-1/4">Key</Table.Head><Table.Head>Value</Table.Head><Table.Head class="w-32">Expires</Table.Head></Table.Row></Table.Header>
      <Table.Body>
        {#each entries as entry (entry.key)}
          <Table.Row data-testid="kv-row-{entry.key}" data-open={open === entry.key} class="cursor-pointer align-top" onclick={() => ontoggle(entry.key)}>
            <Table.Cell data-testid="kv-row-{entry.key}-key" class="font-mono text-xs">{entry.key}</Table.Cell>
            <Table.Cell class="max-w-0 font-mono text-xs">
              {#if open === entry.key}<pre data-testid="kv-row-{entry.key}-value" class="whitespace-pre-wrap">{show(entry.value, true)}</pre>{:else}<span data-testid="kv-row-{entry.key}-value" class="block truncate">{show(entry.value, false)}</span>{/if}
            </Table.Cell>
            <Table.Cell data-testid="kv-row-{entry.key}-expires" class="text-xs text-muted-foreground">{entry.expires_in_secs == null ? "never" : `in ${Math.round(entry.expires_in_secs)} s`}</Table.Cell>
          </Table.Row>
        {/each}
      </Table.Body>
    </Table.Root>
  {/if}
</Surface>
