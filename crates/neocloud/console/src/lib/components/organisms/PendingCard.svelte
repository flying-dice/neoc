<script lang="ts">
  import { Badge } from "$lib/components/ui/badge";
  import * as Card from "$lib/components/ui/card";

  /** Each queue's pending count, with its retry limit when the revision sets one. */
  let { names, pending, maxRetries }: {
    names: string[];
    pending: Record<string, number>;
    maxRetries: Record<string, number | null | undefined>;
  } = $props();
</script>

<Card.Root class="xl:col-span-1">
  <Card.Header><Card.Title class="text-base">Pending</Card.Title></Card.Header>
  <Card.Content class="space-y-1.5">
    {#each names as name (name)}
      <div class="flex items-center gap-2 text-sm">
        <code>{name}</code>
        {#if maxRetries[name] != null}<span class="text-xs text-muted-foreground">max {maxRetries[name]} retries</span>{/if}
        <Badge variant="secondary" class="ml-auto">{pending[name] ?? 0}</Badge>
      </div>
    {/each}
    {#if names.length === 0}<p class="text-sm text-muted-foreground">The live revision declares no queues.</p>{/if}
  </Card.Content>
</Card.Root>
