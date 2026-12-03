<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Label } from "$lib/components/ui/label";
  import type { SourceHints, SourceValues } from "$lib/types";

  /** Change where an app's releases come from: host, repository and token (empty keeps the stored token). */
  let { host: initialHost, location: initialLocation, tokenStored, hints, busy = false, saving = false, onsave, oncancel }: {
    host: string;
    location: string;
    tokenStored: boolean;
    hints: SourceHints;
    /** Something is in progress: the buttons wait. */
    busy?: boolean;
    /** This form's own save is in progress. */
    saving?: boolean;
    /** Resolves true when the new source was saved. */
    onsave: (values: SourceValues) => Promise<boolean>;
    oncancel: () => void;
  } = $props();

  // The form starts from the saved source and is then the person's own draft: later saves do not overwrite what they type.
  // svelte-ignore state_referenced_locally
  let host = $state(initialHost);
  // svelte-ignore state_referenced_locally
  let location = $state(initialLocation);
  let token = $state("");
  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (await onsave({ host, location, token })) token = "";
  }
</script>

<form data-testid="source-edit-form" onsubmit={submit} class="grid gap-3 rounded-lg border p-3">
  <div class="grid gap-1.5">
    <Label for="source-host">Host</Label>
    <Input id="source-host" data-testid="source-edit-host" bind:value={host} placeholder={`empty for ${hints.defaultHost}, or your own host's URL`} />
  </div>
  <div class="grid gap-1.5">
    <Label for="source-location">Repository</Label>
    <Input id="source-location" data-testid="source-edit-location" bind:value={location} required />
  </div>
  <div class="grid gap-1.5">
    <Label for="source-token">Token</Label>
    <Input id="source-token" data-testid="source-edit-token" type="password" autocomplete="off" bind:value={token} placeholder={tokenStored ? "stored (leave empty to keep it)" : "none (public only)"} />
    <p class="text-xs text-muted-foreground">Checked with the host before saving; encrypted at rest, never shown again. A new host needs the token given again.</p>
  </div>
  <div class="flex gap-2">
    <Button data-testid="source-edit-save" type="submit" size="sm" disabled={busy || !location}>{saving ? "Checking…" : "Save source"}</Button>
    <Button data-testid="source-edit-cancel" type="button" size="sm" variant="ghost" onclick={oncancel}>Cancel</Button>
  </div>
</form>
