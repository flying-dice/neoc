<script lang="ts">
  import { IconSend } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import * as Card from "$lib/components/ui/card";
  import { Input } from "$lib/components/ui/input";
  import { Textarea } from "$lib/components/ui/textarea";

  /** Send a test message to a queue: its name, a delay and a body (JSON, or plain text). */
  let { names, queue = $bindable(""), body = $bindable(""), delay = $bindable(0), onsend }: {
    /** The queues to suggest. */
    names: string[];
    queue?: string;
    body?: string;
    delay?: number;
    onsend: () => void;
  } = $props();
  function submit(event: SubmitEvent) {
    event.preventDefault();
    onsend();
  }
</script>

<Card.Root data-testid="send-message-card" class="xl:col-span-2">
  <Card.Header><Card.Title class="text-base">Send a test message</Card.Title></Card.Header>
  <Card.Content>
    <form data-testid="send-message-form" onsubmit={submit} class="grid gap-2">
      <div class="flex gap-2">
        <Input data-testid="send-message-queue" bind:value={queue} list="queue-names" placeholder="queue" class="w-48 font-mono text-xs" />
        <datalist id="queue-names">{#each names as name (name)}<option value={name}></option>{/each}</datalist>
        <Input data-testid="send-message-delay" type="number" min={0} bind:value={delay} class="w-32" aria-label="Delay in seconds" />
        <span class="self-center text-xs text-muted-foreground">s delay</span>
        <Button data-testid="send-message-submit" type="submit" class="ml-auto" disabled={!queue}><IconSend /> Send</Button>
      </div>
      <Textarea data-testid="send-message-body" bind:value={body} class="min-h-20 font-mono text-xs" />
    </form>
  </Card.Content>
</Card.Root>
