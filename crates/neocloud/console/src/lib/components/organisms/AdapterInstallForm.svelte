<script lang="ts" module>
  export const EXAMPLE_SOURCE = `local adapter = require("neocloud:adapter")
local url = adapter.config():get("url")

return {
\texport_batch = function(batch) -- a lib:json array handle
\t\tlocal response = adapter.request("POST", url, batch)
\t\tif response.status >= 300 then error("webhook answered " .. response.status) end
\tend,
}`;
</script>

<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Textarea } from "$lib/components/ui/textarea";
  import Surface from "../atoms/Surface.svelte";
  import type { NewAdapter } from "$lib/types";

  /** Install a telemetry adapter: its name, Luau source, JSON config and granted hosts. */
  let { busy = false, oninstall }: {
    busy?: boolean;
    /** Resolves true when it was installed, so the name can be cleared. */
    oninstall: (adapter: NewAdapter) => Promise<boolean>;
  } = $props();

  let name = $state("");
  let source = $state(EXAMPLE_SOURCE);
  let config = $state('{\n  "url": "https://collector.example.com/ingest"\n}');
  let grants = $state("collector.example.com:443");
  async function install() {
    if (await oninstall({ name, source, config, grants })) name = "";
  }
</script>

<Surface testid="adapter-install-form" class="grid gap-4 p-4 lg:grid-cols-2">
  <div class="space-y-3">
    <h3 class="text-sm font-medium">Install a telemetry adapter</h3>
    <Input data-testid="adapter-install-name" placeholder="name" bind:value={name} />
    <Textarea data-testid="adapter-install-source" class="min-h-56 font-mono text-xs" bind:value={source} spellcheck={false} />
    <Input data-testid="adapter-install-grants" placeholder="granted hosts, comma-separated (host:port)" class="font-mono text-xs" bind:value={grants} />
    <Button data-testid="adapter-install-submit" disabled={busy || !name || !source} onclick={install}>Install and activate</Button>
  </div>
  <div class="space-y-2">
    <h3 class="text-sm font-medium">Config (JSON)</h3>
    <Textarea data-testid="adapter-install-config" class="min-h-40 font-mono text-xs" bind:value={config} spellcheck={false} />
    <p class="text-xs text-muted-foreground">The script reads it with <code>adapter.config()</code>. Use <code>exclude_apps</code> to keep a sink's own destination app out of its batches.</p>
  </div>
</Surface>
