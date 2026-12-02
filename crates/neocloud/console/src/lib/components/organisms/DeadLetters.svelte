<script lang="ts">
  import { IconRefresh } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import * as Table from "$lib/components/ui/table";
  import Empty from "../atoms/Empty.svelte";
  import Surface from "../atoms/Surface.svelte";
  import { ago } from "$lib/format";
  import type { DeadLetter } from "$lib/types";

  /** Messages that ran out of retries, with a button to put them all back. */
  let { letters, onredrive }: { letters: DeadLetter[]; onredrive: () => void } = $props();
</script>

<div class="flex items-center gap-2">
  <h3 class="text-sm font-medium">Dead letters</h3>
  <Badge variant="secondary">{letters.length}</Badge>
  <Button size="sm" variant="outline" class="ml-auto" disabled={letters.length === 0} onclick={onredrive}><IconRefresh /> Redrive all</Button>
</div>
<Surface>
  {#if letters.length === 0}
    <Empty>No dead letters.</Empty>
  {:else}
    <Table.Root>
      <Table.Header><Table.Row><Table.Head>Queue</Table.Head><Table.Head>Body</Table.Head><Table.Head>Attempts</Table.Head><Table.Head>Reason</Table.Head><Table.Head>When</Table.Head></Table.Row></Table.Header>
      <Table.Body>
        {#each letters as letter (letter.id)}
          <Table.Row class="align-top">
            <Table.Cell class="font-mono text-xs">{letter.queue}</Table.Cell>
            <Table.Cell class="max-w-60 truncate font-mono text-xs">{JSON.stringify(letter.body)}</Table.Cell>
            <Table.Cell>{letter.attempts}</Table.Cell>
            <Table.Cell class="max-w-md"><pre class="max-h-24 overflow-auto font-mono text-[11px] whitespace-pre-wrap text-destructive">{letter.reason}</pre></Table.Cell>
            <Table.Cell class="text-xs text-muted-foreground">{ago(letter.at)}</Table.Cell>
          </Table.Row>
        {/each}
      </Table.Body>
    </Table.Root>
  {/if}
</Surface>
