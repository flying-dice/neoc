<script lang="ts">
  import { IconTrash } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import * as Table from "$lib/components/ui/table";
  import Empty from "../atoms/Empty.svelte";
  import Surface from "../atoms/Surface.svelte";
  import { ago, bytes } from "$lib/format";
  import type { Adapter } from "$lib/types";

  /** The installed adapters, with activate/deactivate and remove. */
  let { adapters, busy = false, ontoggle, onremove }: {
    adapters: Adapter[];
    busy?: boolean;
    ontoggle: (adapter: Adapter) => void;
    onremove: (adapter: Adapter) => void;
  } = $props();
</script>

<Surface testid="adapters-table">
  {#if adapters.length === 0}
    <Empty testid="adapters-empty">No adapters installed. App logs go to Postgres (and the console's Logs page).</Empty>
  {:else}
    <Table.Root>
      <Table.Header><Table.Row><Table.Head>Name</Table.Head><Table.Head>Port</Table.Head><Table.Head>Grants</Table.Head><Table.Head>Size</Table.Head><Table.Head>Installed</Table.Head><Table.Head>State</Table.Head><Table.Head /></Table.Row></Table.Header>
      <Table.Body>
        {#each adapters as a (a.name)}
          <Table.Row data-testid="adapter-row-{a.name}">
            <Table.Cell data-testid="adapter-row-{a.name}-name" class="font-medium">{a.name}<div class="font-mono text-[10px] text-muted-foreground">{a.sha256.slice(0, 16)}</div></Table.Cell>
            <Table.Cell data-testid="adapter-row-{a.name}-port">{a.port}</Table.Cell>
            <Table.Cell data-testid="adapter-row-{a.name}-grants" class="font-mono text-xs">{a.grants.join(", ") || "none"}</Table.Cell>
            <Table.Cell data-testid="adapter-row-{a.name}-size">{bytes(a.bytes)}</Table.Cell>
            <Table.Cell data-testid="adapter-row-{a.name}-installed" class="text-muted-foreground">{ago(a.installed_at)}</Table.Cell>
            <Table.Cell><Badge data-testid="adapter-row-{a.name}-state" variant={a.active ? "outline" : "secondary"}>{a.active ? "active" : "inactive"}</Badge></Table.Cell>
            <Table.Cell class="space-x-1 text-right">
              <Button data-testid="adapter-row-{a.name}-toggle" size="sm" variant="outline" disabled={busy} onclick={() => ontoggle(a)}>{a.active ? "Deactivate" : "Activate"}</Button>
              <Button data-testid="adapter-row-{a.name}-remove" size="icon" variant="ghost" aria-label="Remove {a.name}" disabled={busy} onclick={() => onremove(a)}><IconTrash /></Button>
            </Table.Cell>
          </Table.Row>
        {/each}
      </Table.Body>
    </Table.Root>
  {/if}
</Surface>
