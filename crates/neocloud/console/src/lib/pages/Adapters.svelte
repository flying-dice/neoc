<script lang="ts">
  import { IconTrash } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Textarea } from "$lib/components/ui/textarea";
  import * as Table from "$lib/components/ui/table";
  import Page from "$lib/components/app/Page.svelte";
  import Surface from "$lib/components/app/Surface.svelte";
  import Failure from "$lib/components/app/Failure.svelte";
  import Empty from "$lib/components/app/Empty.svelte";
  import { api, message } from "$lib/api";
  import { ago } from "$lib/format";
  import { poll } from "$lib/poll.svelte";
  import type { Adapter } from "$lib/types";

  const EXAMPLE = `local adapter = require("neocloud:adapter")
local url = adapter.config():get("url")

return {
\texport_batch = function(batch) -- a lib:json array handle
\t\tlocal response = adapter.request("POST", url, batch)
\t\tif response.status >= 300 then error("webhook answered " .. response.status) end
\tend,
}`;

  const adapters = poll<{ adapters: Adapter[] }>(() => "/api/adapters", 5000);
  let name = $state("");
  let source = $state(EXAMPLE);
  let config = $state('{\n  "url": "https://collector.example.com/ingest"\n}');
  let grants = $state("collector.example.com:443");
  let failure = $state<string>();
  let busy = $state(false);

  async function run(task: () => Promise<unknown>) {
    busy = true;
    failure = undefined;
    try { await task(); await adapters.reload(); } catch (e) { failure = message(e); } finally { busy = false; }
  }
  const install = () => run(async () => {
    let parsed: unknown;
    try { parsed = JSON.parse(config); } catch { throw new Error("The config is not valid JSON."); }
    await api("/api/adapters", {
      method: "POST",
      json: { name, port: "telemetry", source, config: parsed, grants: grants.split(",").map((g) => g.trim()).filter(Boolean) },
    });
    name = "";
  });
</script>

<Page title="Adapters" description="Luau scripts that implement a port. They run on a sandboxed neoc VM on every node and reach only the hosts you grant. Telemetry is the first adapter-capable port.">
  <Failure error={failure ?? adapters.error} />
  <Surface>
    {#if (adapters.data?.adapters ?? []).length === 0}
      <Empty>No adapters installed. App logs go to Postgres (and the console's Logs page).</Empty>
    {:else}
      <Table.Root>
        <Table.Header><Table.Row><Table.Head>Name</Table.Head><Table.Head>Port</Table.Head><Table.Head>Grants</Table.Head><Table.Head>Size</Table.Head><Table.Head>Installed</Table.Head><Table.Head>State</Table.Head><Table.Head /></Table.Row></Table.Header>
        <Table.Body>
          {#each adapters.data?.adapters ?? [] as a (a.name)}
            <Table.Row>
              <Table.Cell class="font-medium">{a.name}<div class="font-mono text-[10px] text-muted-foreground">{a.sha256.slice(0, 16)}</div></Table.Cell>
              <Table.Cell>{a.port}</Table.Cell>
              <Table.Cell class="font-mono text-xs">{a.grants.join(", ") || "none"}</Table.Cell>
              <Table.Cell>{(a.bytes / 1024).toFixed(1)} KiB</Table.Cell>
              <Table.Cell class="text-muted-foreground">{ago(a.installed_at)}</Table.Cell>
              <Table.Cell><Badge variant={a.active ? "outline" : "secondary"}>{a.active ? "active" : "inactive"}</Badge></Table.Cell>
              <Table.Cell class="space-x-1 text-right">
                <Button size="sm" variant="outline" disabled={busy} onclick={() => run(() => api(`/api/adapters/${a.name}/${a.active ? "deactivate" : "activate"}`, { method: "POST" }))}>{a.active ? "Deactivate" : "Activate"}</Button>
                <Button size="icon" variant="ghost" aria-label="Remove {a.name}" disabled={busy} onclick={() => run(() => api(`/api/adapters/${a.name}`, { method: "DELETE" }))}><IconTrash /></Button>
              </Table.Cell>
            </Table.Row>
          {/each}
        </Table.Body>
      </Table.Root>
    {/if}
  </Surface>
  <Surface class="grid gap-4 p-4 lg:grid-cols-2">
    <div class="space-y-3">
      <h3 class="text-sm font-medium">Install a telemetry adapter</h3>
      <Input placeholder="name" bind:value={name} />
      <Textarea class="min-h-56 font-mono text-xs" bind:value={source} spellcheck={false} />
      <Input placeholder="granted hosts, comma-separated (host:port)" class="font-mono text-xs" bind:value={grants} />
      <Button disabled={busy || !name || !source} onclick={install}>Install and activate</Button>
    </div>
    <div class="space-y-2">
      <h3 class="text-sm font-medium">Config (JSON)</h3>
      <Textarea class="min-h-40 font-mono text-xs" bind:value={config} spellcheck={false} />
      <p class="text-xs text-muted-foreground">The script reads it with <code>adapter.config()</code>. Use <code>exclude_apps</code> to keep a sink's own destination app out of its batches.</p>
    </div>
  </Surface>
</Page>
