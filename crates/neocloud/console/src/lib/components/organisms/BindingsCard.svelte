<script lang="ts">
  import * as Card from "$lib/components/ui/card";
  import BindingRow from "../molecules/BindingRow.svelte";
  import { projectHref, sibling, splitApp } from "$lib/links";
  import { slug } from "$lib/testid";
  import type { BindingEntry } from "$lib/types";

  let { app, allowlist = [], bindings }: { app: string; allowlist?: string[]; bindings: BindingEntry[] } = $props();
  const imports = $derived([...new Set(allowlist)].map((uri) => {
    const [, scheme, owner, resource] = uri.match(/^([a-z]+):\/\/([^/]+)\/([^/]+)$/) ?? [];
    // an owner is written bare, in this app's namespace
    return { uri, scheme, owner, resource, linked: owner && owner !== splitApp(app)[1] && /^[a-z0-9-]+$/.test(owner) };
  }));
</script>

<Card.Root data-testid="resource-allowlist-card">
  <Card.Header>
    <Card.Title class="text-base">Resource allowlist</Card.Title>
  </Card.Header>
  <Card.Content class="space-y-1.5 text-sm">
    {#each imports as entry (entry.uri)}
      <div data-testid="resource-import-{slug(entry.uri)}" class="font-mono break-all">
        {#if entry.linked && entry.owner}
          <span>{entry.scheme}://</span><a data-testid="resource-import-{slug(entry.uri)}-owner" class="underline" href={projectHref(sibling(app, entry.owner))}>{entry.owner}</a><span>/{entry.resource}</span>
        {:else}
          {entry.uri}
        {/if}
      </div>
    {/each}
    {#if bindings.length > 0}
      <p class="text-muted-foreground">Historical named bindings</p>
      {#each bindings as binding (binding.name)}
        <BindingRow {binding} {app} testid="binding-row-{binding.name}" />
      {/each}
    {:else if imports.length === 0}
      <p data-testid="resource-allowlist-empty" class="text-muted-foreground">None.</p>
    {/if}
  </Card.Content>
</Card.Root>
