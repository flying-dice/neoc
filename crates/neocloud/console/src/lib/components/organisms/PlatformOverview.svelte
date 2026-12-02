<script lang="ts">
  import { Badge } from "$lib/components/ui/badge";
  import * as Card from "$lib/components/ui/card";
  import * as Table from "$lib/components/ui/table";
  import Surface from "../atoms/Surface.svelte";
  import Stat from "../molecules/Stat.svelte";
  import type { Platform } from "$lib/types";

  /** What the node is configured with: its adapters per port, its limits and security, and the modules apps can require. */
  let { platform: p }: { platform: Platform } = $props();
</script>

<div class="grid gap-4 xl:grid-cols-2">
  <Surface>
    <Table.Root>
      <Table.Header><Table.Row><Table.Head>Port</Table.Head><Table.Head>Adapter</Table.Head></Table.Row></Table.Header>
      <Table.Body>
        {#each Object.entries(p.adapters) as [port, adapter] (port)}
          <Table.Row>
            <Table.Cell class="font-medium">{port}</Table.Cell>
            <Table.Cell class="font-mono text-xs">{Array.isArray(adapter) ? adapter.join(", ") : adapter}</Table.Cell>
          </Table.Row>
        {/each}
      </Table.Body>
    </Table.Root>
  </Surface>
  <Card.Root>
    <Card.Header><Card.Title class="text-base">Limits and security</Card.Title><Card.Description>as configured on {p.node}</Card.Description></Card.Header>
    <Card.Content class="grid grid-cols-2 gap-3 text-sm">
      <Stat label="Call budget">{p.limits.call_budget_ms} ms</Stat>
      <Stat label="VM heap">{p.limits.vm_memory_mb} MiB</Stat>
      <Stat label="VMs per app per node">{p.limits.pool_size}</Stat>
      <Stat label="Unload when idle">{p.limits.idle_evict_secs} s</Stat>
      <Stat label="Secrets">{p.security.secrets_encrypted ? "encrypted at rest" : "not encrypted (no cluster key)"}</Stat>
      <Stat label="Control API">{p.security.api_token ? "bearer token" : "open (no token)"}</Stat>
    </Card.Content>
  </Card.Root>
</div>
<Card.Root>
  <Card.Header><Card.Title class="text-base">Modules apps can require</Card.Title></Card.Header>
  <Card.Content class="flex flex-wrap gap-1.5">
    {#each p.modules.platform as m (m)}<Badge>{m}</Badge>{/each}
    {#each p.modules.library as m (m)}<Badge variant="outline" class="font-mono text-[11px]">{m}</Badge>{/each}
  </Card.Content>
</Card.Root>
