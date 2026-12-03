<script lang="ts">
  import { IconPackage } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import ChoiceGroup from "../molecules/ChoiceGroup.svelte";
  import DashedCardForm from "../molecules/DashedCardForm.svelte";
  import NameInput from "../molecules/NameInput.svelte";
  import type { NewSource, SourceKindView } from "$lib/types";

  /** The dashed "Add from releases" card: an app name and where its release archives are (host, repository, token, asset). */
  let { kinds, adding = false, failure, onadd }: {
    kinds: SourceKindView[];
    adding?: boolean;
    failure?: string;
    /** Resolves true when the app was added, so the token can be dropped. */
    onadd: (source: NewSource) => Promise<boolean>;
  } = $props();

  let name = $state("");
  let kind = $state("github");
  let host = $state("");
  let location = $state("");
  let token = $state("");
  let asset = $state("");
  let autoDeploy = $state(true);
  const hints = $derived(kinds.find((k) => k.kind === kind));
  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (await onadd({ name, kind, host, location, token, asset, autoDeploy })) token = "";
  }
</script>

<DashedCardForm testid="add-from-releases-form" title="Add from releases" {failure} onsubmit={submit}>
  {#snippet icon()}<IconPackage class="size-4" />{/snippet}
  <NameInput testid="add-from-releases-name" bind:value={name} placeholder="my-app" label="App name" />
  <ChoiceGroup testid="add-from-releases-kind" choices={kinds.map((k) => ({ value: k.kind, label: k.title, icon: k.kind }))} value={kind} label="Where the releases are" onchange={(k) => (kind = k)} chipClass="flex items-center gap-1" />
  <Input data-testid="add-from-releases-host" bind:value={host} placeholder={hints?.hostPlaceholder ?? "host"} aria-label="Host" />
  <Input data-testid="add-from-releases-location" bind:value={location} placeholder={hints?.locationPlaceholder ?? "repository or its URL"} aria-label="Repository" />
  <Input data-testid="add-from-releases-token" bind:value={token} type="password" autocomplete="off" placeholder={hints?.tokenPlaceholder ?? "token"} aria-label="Token" />
  <Input data-testid="add-from-releases-asset" bind:value={asset} placeholder="asset pattern (optional)" aria-label="Asset pattern" class="font-mono text-xs" />
  <label class="flex items-center gap-2 text-xs"><input type="checkbox" data-testid="add-from-releases-auto-deploy" bind:checked={autoDeploy} class="size-3.5 accent-primary" /> Deploy new releases automatically</label>
  <Button data-testid="add-from-releases-submit" type="submit" size="sm" disabled={!name || !location || adding}>{adding ? "Checking…" : "Add to catalog"}</Button>
  <p class="text-xs text-muted-foreground">The token belongs to this app: it is encrypted at rest and never shown again.</p>
</DashedCardForm>
