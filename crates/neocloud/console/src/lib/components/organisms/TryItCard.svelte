<script lang="ts">
  import { IconPlayerPlay } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import * as Card from "$lib/components/ui/card";
  import { Input } from "$lib/components/ui/input";
  import { Textarea } from "$lib/components/ui/textarea";
  import Failure from "../atoms/Failure.svelte";
  import type { InvokeResult } from "$lib/types";

  /** Send a request to the live revision and read the answer. */
  let { method = $bindable("GET"), path = $bindable("/"), body = $bindable(""), result, failure, onsend }: {
    method?: string;
    path?: string;
    body?: string;
    result?: InvokeResult;
    failure?: string;
    onsend: () => void;
  } = $props();

  const pretty = (text: string) => { try { return JSON.stringify(JSON.parse(text), null, 2); } catch { return text; } };
  function submit(event: SubmitEvent) {
    event.preventDefault();
    onsend();
  }
</script>

<Card.Root data-testid="try-it-card" class="xl:col-span-2">
  <Card.Header><Card.Title class="text-base">Try it</Card.Title><Card.Description>Send a request to the live revision on the node serving the console.</Card.Description></Card.Header>
  <Card.Content class="space-y-3">
    <form data-testid="try-it-form" onsubmit={submit} class="flex flex-wrap gap-2">
      <select data-testid="try-it-method" bind:value={method} class="h-9 rounded-md border bg-background px-2 text-sm" aria-label="Method">
        {#each ["GET", "POST", "PUT", "PATCH", "DELETE"] as m (m)}<option>{m}</option>{/each}
      </select>
      <Input data-testid="try-it-path" bind:value={path} class="min-w-48 flex-1 font-mono" aria-label="Path" />
      <Button data-testid="try-it-send" type="submit"><IconPlayerPlay /> Send</Button>
    </form>
    {#if method !== "GET" && method !== "DELETE"}
      <Textarea data-testid="try-it-body" bind:value={body} placeholder={'{"text": "a JSON body"}'} class="min-h-20 font-mono text-xs" />
    {/if}
    <Failure error={failure} testid="try-it-error" />
    {#if result}
      <div data-testid="try-it-result" class="flex flex-wrap items-center gap-2 text-xs">
        <Badge data-testid="try-it-status" variant={result.status < 400 ? "outline" : "destructive"}>{result.status}</Badge>
        <span class="text-muted-foreground">{result.ms} ms · {result.node} · {result.headers["content-type"] ?? ""}</span>
      </div>
      <pre data-testid="try-it-response" class="max-h-96 overflow-auto rounded-md border bg-muted/40 p-3 font-mono text-xs whitespace-pre-wrap">{pretty(result.body)}</pre>
    {/if}
  </Card.Content>
</Card.Root>
