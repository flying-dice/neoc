<script lang="ts">
  import * as Card from "$lib/components/ui/card";
  import ResourceRow from "../molecules/ResourceRow.svelte";
  import type { ResourceEntry } from "$lib/types";

  /** What the app owns besides its defaults, and who it shares each with. */
  let { resources }: { resources: ResourceEntry[] } = $props();
</script>

<Card.Root>
  <Card.Header>
    <Card.Title class="text-base">Resources</Card.Title>
    <Card.Description>What this app owns besides its defaults, and who it shares each with.</Card.Description>
  </Card.Header>
  <Card.Content class="space-y-1.5 text-sm">
    {#each resources as entry (entry.kind + entry.name)}
      <ResourceRow {entry} />
    {:else}<p class="text-muted-foreground">None.</p>{/each}
  </Card.Content>
</Card.Root>
