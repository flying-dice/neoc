<script lang="ts">
  import * as Card from "$lib/components/ui/card";
  import BindingRow from "../molecules/BindingRow.svelte";
  import type { BindingEntry } from "$lib/types";

  /** The resources this app reaches by name. */
  let { app, bindings }: { app: string; bindings: BindingEntry[] } = $props();
</script>

<Card.Root data-testid="bindings-card">
  <Card.Header>
    <Card.Title class="text-base">Bindings</Card.Title>
    <Card.Description>Resources this app reaches by name: <code>kv.bind</code>, <code>queue.bind</code>, <code>sql.bind</code>.</Card.Description>
  </Card.Header>
  <Card.Content class="space-y-1.5 text-sm">
    {#each bindings as binding (binding.name)}
      <BindingRow {binding} {app} testid="binding-row-{binding.name}" />
    {:else}<p data-testid="bindings-empty" class="text-muted-foreground">None.</p>{/each}
  </Card.Content>
</Card.Root>
