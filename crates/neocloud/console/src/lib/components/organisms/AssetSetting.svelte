<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Label } from "$lib/components/ui/label";

  /** Which archive of a release the app takes: a name pattern, saved on its own. */
  let { asset, disabled = false, onsave }: {
    /** The saved pattern. */
    asset: string;
    disabled?: boolean;
    onsave: (pattern: string) => Promise<void>;
  } = $props();

  let pattern = $state<string>();
  const shown = $derived(pattern ?? asset);
</script>

<div data-testid="asset-setting" class="grid gap-2">
  <Label for="asset">Asset</Label>
  <div class="flex gap-2">
    <Input id="asset" data-testid="asset-setting-input" value={shown} oninput={(e) => (pattern = e.currentTarget.value)} placeholder="the release's only .tar.gz" class="font-mono text-xs" />
    <Button data-testid="asset-setting-save" size="sm" variant="outline" disabled={disabled || pattern === undefined || pattern === asset}
      onclick={() => pattern !== undefined && onsave(pattern).then(() => (pattern = undefined))}>Save</Button>
  </div>
  <p class="text-xs text-muted-foreground">Use <code>*</code> as a wildcard, like <code>my-app-*.tar.gz</code>. For a sealed app, include the node target and <code>.app.ntar</code> or <code>.app.ntar.gz</code>.</p>
</div>
