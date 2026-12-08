<script lang="ts">
  import { IconServer2 } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import * as Card from "$lib/components/ui/card";
  import StatusBadge from "../molecules/StatusBadge.svelte";
  import { mib } from "$lib/format";
  import { slug } from "$lib/testid";
  import { projectHref } from "$lib/links";
  import type { NodeView } from "$lib/types";

  /**
   * One node: its health, its heartbeat, the apps it has loaded and the native modules it offers (none until an app
   * carries its own in its `.app.ntar`, NEOC-768). `clusterNative` is every native module offered anywhere in the
   * cluster: one this node lacks is flagged, because an app granted it can't load here.
   */
  let { node, servingYou = false, clusterNative = [] }: { node: NodeView; servingYou?: boolean; clusterNative?: string[] } = $props();
  const missing = $derived(clusterNative.filter((module) => !node.native.includes(module)));
</script>

<Card.Root data-testid="node-card-{node.name}">
  <Card.Header>
    <Card.Title class="flex items-center gap-2 text-base">
      <IconServer2 class="size-4 text-muted-foreground" />{node.name}
      {#if servingYou}<Badge data-testid="node-card-{node.name}-serving" variant="secondary" class="text-[10px]">serving you</Badge>{/if}
      <StatusBadge testid="node-card-{node.name}-health" variant={node.healthy ? "outline" : "destructive"} tone={node.healthy ? "ok" : "onDanger"} class="ml-auto gap-1">{node.healthy ? "healthy" : "missing"}</StatusBadge>
    </Card.Title>
    <Card.Description data-testid="node-card-{node.name}-heartbeat">heartbeat {node.heartbeat_age_secs.toFixed(1)} s ago</Card.Description>
  </Card.Header>
  <Card.Content>
    {#if node.apps.length === 0}
      <p data-testid="node-card-{node.name}-no-apps" class="text-sm text-muted-foreground">No apps loaded.</p>
    {:else}
      <ul class="space-y-1.5 text-sm">
        {#each node.apps as app (app.key)}
          <li data-testid="node-card-{node.name}-app-{slug(app.key)}" class="flex items-center gap-2">
            <a data-testid="node-card-{node.name}-app-{slug(app.key)}-link" class="font-medium hover:underline" href={projectHref(app.app)}>{app.key}</a>
            <span class="ml-auto text-xs text-muted-foreground">{app.vms} VMs · {mib(app.memory_bytes)} · idle {app.idle_secs}s · {app.loaded_from} {app.load_ms}ms</span>
          </li>
        {/each}
      </ul>
    {/if}
    {#if node.native.length > 0 || missing.length > 0}
      <div data-testid="node-card-{node.name}-native" class="mt-3 border-t pt-3">
        <p class="mb-1.5 text-xs font-medium text-muted-foreground">Native modules</p>
        <ul class="flex flex-wrap gap-1.5" aria-label="Native modules on {node.name}">
          {#each node.native as module (module)}
            <li><Badge data-testid="node-card-{node.name}-native-{slug(module)}" variant="outline" class="font-mono text-[11px]">{module}</Badge></li>
          {/each}
          {#each missing as module (module)}
            <li><Badge data-testid="node-card-{node.name}-native-{slug(module)}-missing" variant="destructive" class="font-mono text-[11px]" title="Installed on other nodes, not on this one: an app granted it can't load here">{module} missing</Badge></li>
          {/each}
        </ul>
      </div>
    {/if}
  </Card.Content>
</Card.Root>
