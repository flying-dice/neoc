<script lang="ts">
  import { IconServer2 } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import * as Card from "$lib/components/ui/card";
  import * as Table from "$lib/components/ui/table";
  import Page from "$lib/components/app/Page.svelte";
  import Surface from "$lib/components/app/Surface.svelte";
  import Failure from "$lib/components/app/Failure.svelte";
  import Empty from "$lib/components/app/Empty.svelte";
  import { mib } from "$lib/format";
  import { poll } from "$lib/poll.svelte";
  import { projectHref } from "$lib/route.svelte";
  import type { Cluster, Platform } from "$lib/types";

  const cluster = poll<Cluster>(() => "/api/cluster", 3000);
  const platform = poll<Platform>(() => "/api/platform", 15_000);
  const appOf = (key: string) => key.split("@")[0]!;
</script>

<Page title="Cluster" description="Identical nodes sharing one Postgres. Each loads an app on its first request and unloads it when idle.">
  <Failure error={cluster.error} />
  <div class="grid gap-4 lg:grid-cols-3">
    {#each cluster.data?.nodes ?? [] as node (node.name)}
      <Card.Root>
        <Card.Header>
          <Card.Title class="flex items-center gap-2 text-base">
            <IconServer2 class="size-4 text-muted-foreground" />{node.name}
            {#if node.name === cluster.data?.served_by}<Badge variant="secondary" class="text-[10px]">serving you</Badge>{/if}
            <Badge variant={node.healthy ? "outline" : "destructive"} class="ml-auto gap-1">
              <span class="size-1.5 rounded-full {node.healthy ? 'bg-emerald-500' : 'bg-white'}"></span>{node.healthy ? "healthy" : "missing"}
            </Badge>
          </Card.Title>
          <Card.Description>heartbeat {node.heartbeat_age_secs.toFixed(1)} s ago</Card.Description>
        </Card.Header>
        <Card.Content>
          {#if Object.keys(node.loaded).length === 0}
            <p class="text-sm text-muted-foreground">No apps loaded.</p>
          {:else}
            <ul class="space-y-1.5 text-sm">
              {#each Object.entries(node.loaded) as [key, app] (key)}
                <li class="flex items-center gap-2">
                  <a class="font-medium hover:underline" href={projectHref(appOf(key))}>{key}</a>
                  <span class="ml-auto text-xs text-muted-foreground">{app.vms} VMs · {mib(app.memory_bytes)} · idle {app.idle_secs}s · {app.loaded_from} {app.load_ms}ms</span>
                </li>
              {/each}
            </ul>
          {/if}
        </Card.Content>
      </Card.Root>
    {/each}
  </div>

  {#if platform.data}
    {@const p = platform.data}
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
          <div><div class="text-muted-foreground">Call budget</div>{p.limits.call_budget_ms} ms</div>
          <div><div class="text-muted-foreground">VM heap</div>{p.limits.vm_memory_mb} MiB</div>
          <div><div class="text-muted-foreground">VMs per app per node</div>{p.limits.pool_size}</div>
          <div><div class="text-muted-foreground">Unload when idle</div>{p.limits.idle_evict_secs} s</div>
          <div><div class="text-muted-foreground">Secrets</div>{p.security.secrets_encrypted ? "encrypted at rest" : "not encrypted (no cluster key)"}</div>
          <div><div class="text-muted-foreground">Control API</div>{p.security.api_token ? "bearer token" : "open (no token)"}</div>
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
  {/if}
  {#if !cluster.data && !cluster.error}<Empty>Loading…</Empty>{/if}
</Page>
