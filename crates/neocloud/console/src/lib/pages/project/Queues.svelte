<script lang="ts">
  import { IconRefresh, IconSend } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import * as Card from "$lib/components/ui/card";
  import { Input } from "$lib/components/ui/input";
  import { Textarea } from "$lib/components/ui/textarea";
  import * as Table from "$lib/components/ui/table";
  import Page from "$lib/components/app/Page.svelte";
  import Surface from "$lib/components/app/Surface.svelte";
  import Failure from "$lib/components/app/Failure.svelte";
  import Empty from "$lib/components/app/Empty.svelte";
  import { activeApp } from "$lib/active.svelte";
  import { api, message } from "$lib/api";
  import { ago } from "$lib/format";
  import { poll } from "$lib/poll.svelte";
  import type { DeadLetter } from "$lib/types";

  let { app }: { app: string } = $props();
  const live = activeApp(() => app);
  const queues = poll<{ adapter: string; pending: Record<string, number>; dead_letters: DeadLetter[] }>(() => `/api/apps/${app}/queues`, 2000);
  const names = $derived([...new Set([...Object.keys(live.bundle?.queues ?? {}), ...Object.keys(queues.data?.pending ?? {})])].sort());

  let queue = $state("");
  let body = $state('{"task": "resize"}');
  let delay = $state(0);
  let failure = $state<string>();
  let notice = $state<string>();
  $effect(() => { if (!queue && names.length) queue = names[0]!; });

  async function send(event: SubmitEvent) {
    event.preventDefault();
    failure = undefined;
    notice = undefined;
    let parsed: unknown;
    try { parsed = JSON.parse(body); } catch { parsed = body; }
    try {
      const result = await api<{ id: number }>(`/api/apps/${app}/queues/${queue}/messages`, { method: "POST", json: { body: parsed, delay } });
      notice = `Sent message ${result.id} to ${queue}.`;
      await queues.reload();
    } catch (e) { failure = message(e); }
  }
  async function redrive() {
    failure = undefined;
    try {
      const result = await api<{ redriven: number }>(`/api/apps/${app}/dead-letters/redrive`, { method: "POST" });
      notice = `Redrove ${result.redriven} message${result.redriven === 1 ? "" : "s"}.`;
      await queues.reload();
    } catch (e) { failure = message(e); }
  }
</script>

<Page title="Queues" description="Messages the app sends with require(&quot;neocloud:queue&quot;).send and handles with on_message: delivered at least once, retried with backoff, dead-lettered after max_retries.">
  {#snippet actions()}{#if queues.data}<Badge variant="outline">adapter: {queues.data.adapter}</Badge>{/if}{/snippet}
  <Failure error={failure ?? queues.error} />
  {#if notice}<p class="rounded-md border border-emerald-500/30 bg-emerald-500/5 px-3 py-2 text-sm text-emerald-700 dark:text-emerald-400">{notice}</p>{/if}
  <div class="grid gap-4 xl:grid-cols-3">
    <Card.Root class="xl:col-span-1">
      <Card.Header><Card.Title class="text-base">Pending</Card.Title></Card.Header>
      <Card.Content class="space-y-1.5">
        {#each names as name (name)}
          <div class="flex items-center gap-2 text-sm">
            <code>{name}</code>
            {#if live.bundle?.queues[name]?.max_retries != null}<span class="text-xs text-muted-foreground">max {live.bundle.queues[name]!.max_retries} retries</span>{/if}
            <Badge variant="secondary" class="ml-auto">{queues.data?.pending[name] ?? 0}</Badge>
          </div>
        {/each}
        {#if names.length === 0}<p class="text-sm text-muted-foreground">The live revision declares no queues.</p>{/if}
      </Card.Content>
    </Card.Root>
    <Card.Root class="xl:col-span-2">
      <Card.Header><Card.Title class="text-base">Send a test message</Card.Title></Card.Header>
      <Card.Content>
        <form onsubmit={send} class="grid gap-2">
          <div class="flex gap-2">
            <Input bind:value={queue} list="queue-names" placeholder="queue" class="w-48 font-mono text-xs" />
            <datalist id="queue-names">{#each names as name (name)}<option value={name}></option>{/each}</datalist>
            <Input type="number" min={0} bind:value={delay} class="w-32" aria-label="Delay in seconds" />
            <span class="self-center text-xs text-muted-foreground">s delay</span>
            <Button type="submit" class="ml-auto" disabled={!queue}><IconSend /> Send</Button>
          </div>
          <Textarea bind:value={body} class="min-h-20 font-mono text-xs" />
        </form>
      </Card.Content>
    </Card.Root>
  </div>
  <div class="flex items-center gap-2">
    <h3 class="text-sm font-medium">Dead letters</h3>
    <Badge variant="secondary">{queues.data?.dead_letters.length ?? 0}</Badge>
    <Button size="sm" variant="outline" class="ml-auto" disabled={!queues.data?.dead_letters.length} onclick={redrive}><IconRefresh /> Redrive all</Button>
  </div>
  <Surface>
    {#if (queues.data?.dead_letters ?? []).length === 0}
      <Empty>No dead letters.</Empty>
    {:else}
      <Table.Root>
        <Table.Header><Table.Row><Table.Head>Queue</Table.Head><Table.Head>Body</Table.Head><Table.Head>Attempts</Table.Head><Table.Head>Reason</Table.Head><Table.Head>When</Table.Head></Table.Row></Table.Header>
        <Table.Body>
          {#each queues.data?.dead_letters ?? [] as letter (letter.id)}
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
</Page>
