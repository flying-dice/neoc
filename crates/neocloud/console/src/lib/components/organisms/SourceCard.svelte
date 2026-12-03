<script lang="ts">
  import { IconRefresh, IconTrash } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import * as Card from "$lib/components/ui/card";
  import CheckField from "../molecules/CheckField.svelte";
  import AssetSetting from "./AssetSetting.svelte";
  import SourceEditForm from "./SourceEditForm.svelte";
  import SourceSummary from "./SourceSummary.svelte";
  import type { CatalogApp, ReleaseAction, SourceChanges, SourceHints, SourceValues } from "$lib/types";

  /** An app's release source: where it comes from, what is live, the auto-deploy and asset settings, and changing or removing the source. */
  let { view, hostLabel, hints, busy, onsave, onsavesource, onremovetoken, onsync, onremove }: {
    view: CatalogApp;
    /** The host the releases are read from, without its scheme. */
    hostLabel: string;
    hints: SourceHints;
    /** What is in progress, if anything. */
    busy?: ReleaseAction;
    onsave: (changes: SourceChanges) => Promise<void>;
    /** Resolves true when the new source was saved, so the form can close. */
    onsavesource: (values: SourceValues) => Promise<boolean>;
    onremovetoken: () => void;
    onsync: () => void;
    onremove: () => void;
  } = $props();

  let editing = $state(false);
  const waiting = $derived(busy !== undefined);
  async function saveSource(values: SourceValues) {
    const saved = await onsavesource(values);
    if (saved) editing = false;
    return saved;
  }
</script>

<Card.Root data-testid="source-card">
  <SourceSummary {view} {hostLabel} />
  <Card.Content class="space-y-4">
    <CheckField testid="source-auto-deploy" checked={view.auto_deploy} disabled={waiting} title="Auto-deploy"
      hint="The newest release goes live as soon as it is synced. Off: pick the version below." onchange={(checked) => onsave({ auto_deploy: checked })} />
    <CheckField testid="source-previews" checked={view.previews} disabled={waiting || !view.auto_deploy} title="Preview prereleases"
      hint="With auto-deploy, newer prereleases are built as previews." onchange={(checked) => onsave({ previews: checked })} />
    <AssetSetting asset={view.asset ?? ""} disabled={waiting} onsave={(asset) => onsave({ asset })} />
    {#if editing}
      <SourceEditForm host={view.host} location={view.location} tokenStored={view.token} {hints} busy={waiting} saving={busy?.kind === "source"}
        onsave={saveSource} oncancel={() => (editing = false)} />
    {/if}
    <div class="flex flex-wrap gap-2 border-t pt-3">
      {#if !editing}<Button data-testid="source-change" size="sm" variant="outline" disabled={waiting} onclick={() => (editing = true)}>Change source</Button>{/if}
      {#if view.token && !editing}<Button data-testid="source-remove-token" size="sm" variant="ghost" disabled={waiting} onclick={onremovetoken}>Remove token</Button>{/if}
      <Button data-testid="source-sync" size="sm" disabled={waiting} onclick={onsync}><IconRefresh /> {busy?.kind === "sync" ? "Syncing…" : "Sync now"}</Button>
      <Button data-testid="source-remove" size="sm" variant="ghost" class="text-destructive" disabled={waiting} onclick={onremove}><IconTrash /> Remove from catalog</Button>
    </div>
  </Card.Content>
</Card.Root>
