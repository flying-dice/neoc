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

<Surface>
  {#if entries.length === 0}
    <Empty>{loading ? "Loading…" : prefix ? `No keys start with “${prefix}”.` : "No keys yet."}</Empty>
  {:else}
    <Table.Root>
      <Table.Header><Table.Row><Table.Head class="w-1/4">Key</Table.Head><Table.Head>Value</Table.Head><Table.Head class="w-32">Expires</Table.Head></Table.Row></Table.Header>
      <Table.Body>
        {#each entries as entry (entry.key)}
          <Table.Row class="cursor-pointer align-top" onclick={() => ontoggle(entry.key)}>
            <Table.Cell class="font-mono text-xs">{entry.key}</Table.Cell>
            <Table.Cell class="max-w-0 font-mono text-xs">
              {#if open === entry.key}<pre class="whitespace-pre-wrap">{show(entry.value, true)}</pre>{:else}<span class="block truncate">{show(entry.value, false)}</span>{/if}
            </Table.Cell>
            <Table.Cell class="text-xs text-muted-foreground">{entry.expires_in_secs == null ? "never" : `in ${Math.round(entry.expires_in_secs)} s`}</Table.Cell>
          </Table.Row>
        {/each}
      </Table.Body>
    </Table.Root>
  {/if}
</Surface>
