<script lang="ts">
  import { Badge } from "$lib/components/ui/badge";
  import * as Card from "$lib/components/ui/card";
  import * as Table from "$lib/components/ui/table";
  import Surface from "../atoms/Surface.svelte";
  import { slug } from "$lib/testid";
  import Stat from "../molecules/Stat.svelte";
  import type { Platform } from "$lib/types";

  /** What the node is configured with: its adapters per port, its limits and security, and the modules apps can require. */
  let { platform: p }: { platform: Platform } = $props();
</script>

<div data-testid="platform-overview" class="grid gap-4 xl:grid-cols-2">
  <Surface testid="platform-adapters">
    <Table.Root>
      <Table.Header><Table.Row><Table.Head>Port</Table.Head><Table.Head>Adapter</Table.Head></Table.Row></Table.Header>
      <Table.Body>
        {#each Object.entries(p.adapters) as [port, adapter] (port)}
          <Table.Row data-testid="platform-adapter-{slug(port)}">
            <Table.Cell class="font-medium">{port}</Table.Cell>
            <Table.Cell data-testid="platform-adapter-{slug(port)}-value" class="font-mono text-xs">{Array.isArray(adapter) ? adapter.join(", ") : adapter}</Table.Cell>
          </Table.Row>
        {/each}
      </Table.Body>
    </Table.Root>
  </Surface>
  <Card.Root data-testid="platform-limits">
    <Card.Header><Card.Title class="text-base">Limits and security</Card.Title><Card.Description>as configured on {p.node}</Card.Description></Card.Header>
    <Card.Content class="grid grid-cols-2 gap-3 text-sm">
      <Stat testid="platform-call-budget" label="Call budget">{p.limits.call_budget_ms} ms</Stat>
      <Stat testid="platform-vm-heap" label="VM heap">{p.limits.vm_memory_mb} MiB</Stat>
      <Stat testid="platform-pool-size" label="VMs per app per node">{p.limits.pool_size}</Stat>
      <Stat testid="platform-idle-evict" label="Unload when idle">{p.limits.idle_evict_secs} s</Stat>
      <Stat testid="platform-secrets" label="Secrets">{p.security.secrets_encrypted ? "encrypted at rest" : "not encrypted (no cluster key)"}</Stat>
      <Stat testid="platform-control-api" label="Control API">{p.security.api_token ? "bearer token" : "open (no token)"}</Stat>
    </Card.Content>
  </Card.Root>
</div>
<Card.Root data-testid="platform-modules">
  <Card.Header><Card.Title class="text-base">Modules apps can require</Card.Title></Card.Header>
  <Card.Content class="flex flex-wrap gap-1.5">
    {#each p.modules.platform as m (m)}<Badge data-testid="platform-module-{slug(m)}">{m}</Badge>{/each}
    {#each p.modules.library as m (m)}<Badge data-testid="platform-module-{slug(m)}" variant="outline" class="font-mono text-[11px]">{m}</Badge>{/each}
  </Card.Content>
</Card.Root>
