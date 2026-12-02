<script lang="ts">
  import { IconSearch } from "@tabler/icons-svelte-runes";
  import { Input } from "$lib/components/ui/input";
  import * as Table from "$lib/components/ui/table";
  import Page from "$lib/components/app/Page.svelte";
  import Surface from "$lib/components/app/Surface.svelte";
  import Failure from "$lib/components/app/Failure.svelte";
  import Empty from "$lib/components/app/Empty.svelte";
  import { poll } from "$lib/poll.svelte";
  import type { KvEntry } from "$lib/types";

  let { app }: { app: string } = $props();
  let prefix = $state("");
  const entries = poll<{ entries: KvEntry[] }>(() => `/api/apps/${app}/kv?prefix=${encodeURIComponent(prefix)}`, 5000);
  let open = $state<string>();
  const show = (value: unknown, full: boolean) => (full ? JSON.stringify(value, null, 2) : JSON.stringify(value));
</script>

<Page title="Key-value" description="What the app keeps with require(&quot;neocloud:kv&quot;): JSON values by key, with optional expiry. Click a row to see the whole value.">
  {#snippet actions()}
    <div class="relative w-72">
      <IconSearch class="absolute top-2.5 left-2.5 size-4 text-muted-foreground" />
      <Input bind:value={prefix} placeholder="key prefix" class="pl-8 font-mono text-xs" />
    </div>
  {/snippet}
  <Failure error={entries.error} />
  <Surface>
    {#if (entries.data?.entries ?? []).length === 0}
      <Empty>{entries.loading ? "Loading…" : prefix ? `No keys start with “${prefix}”.` : "No keys yet."}</Empty>
    {:else}
      <Table.Root>
        <Table.Header><Table.Row><Table.Head class="w-1/4">Key</Table.Head><Table.Head>Value</Table.Head><Table.Head class="w-32">Expires</Table.Head></Table.Row></Table.Header>
        <Table.Body>
          {#each entries.data?.entries ?? [] as entry (entry.key)}
            <Table.Row class="cursor-pointer align-top" onclick={() => (open = open === entry.key ? undefined : entry.key)}>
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
</Page>
