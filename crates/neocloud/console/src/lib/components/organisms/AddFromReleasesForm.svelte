<script module lang="ts">
  export type ReleaseDraft = { name: string; host: string; location: string; asset: string; policy?: "manual" | "automatic" };
</script>

<script lang="ts">
  import { IconChevronLeft } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import * as Dialog from "$lib/components/ui/dialog";
  import { Input } from "$lib/components/ui/input";
  import { Label } from "$lib/components/ui/label";
  import Failure from "../atoms/Failure.svelte";
  import { untrack } from "svelte";
  import NameInput from "../molecules/NameInput.svelte";
  import type { NewSource, SourceKindView } from "$lib/types";

  /** Add an app from one release host's archives (GitHub or GitLab, public or self-hosted): an app name, host, repository, optional token, asset pattern and auto-deploy. The Add project dialog's form for a release host. */
  let { kind, initial, adding = false, failure, onadd, onback, oncancel }: {
    /** The release host the archives come from, with its hints. */
    kind: SourceKindView;
    initial?: ReleaseDraft;
    adding?: boolean;
    failure?: string;
    /** Resolves true when the app was added, so the token can be dropped. */
    onadd: (source: NewSource) => Promise<boolean>;
    /** Back to the choice of how to add a project. */
    onback?: (draft: ReleaseDraft) => void;
    oncancel?: () => void;
  } = $props();

  let draft: ReleaseDraft = $state(untrack(() => ({ name: "", host: "", location: "", asset: "", ...initial })));
  let token = $state("");
  const policies = [
      { value: "manual", id: "manual", label: "When I deploy them", hint: "New releases wait for you to deploy them, including the first." },
      { value: "automatic", id: "auto-deploy", label: "Automatically", hint: "Eligible releases go live when they sync, including the first." }
    ] as const;
  const ready = $derived(Boolean(draft.name.trim() && draft.location.trim() && draft.policy));
  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!ready || adding) return;
    const { name, location, host, asset, policy } = draft;
    if (await onadd({ name: name.trim(), kind: kind.kind, host, location: location.trim(), token, asset, autoDeploy: policy === "automatic" })) token = "";
  }
</script>

<form data-testid="add-from-releases-form" data-kind={kind.kind} onsubmit={submit} class="grid gap-4">
  <div class="grid gap-2">
    <Label data-testid="add-from-releases-name-label" for="add-from-releases-name">App name</Label>
    <NameInput testid="add-from-releases-name" id="add-from-releases-name" bind:value={draft.name} placeholder="my-app" label="App name" />
  </div>
  <div class="grid gap-2">
    <Label data-testid="add-from-releases-host-label" for="add-from-releases-host">Host</Label>
    <Input id="add-from-releases-host" data-testid="add-from-releases-host" bind:value={draft.host} placeholder={kind.hostPlaceholder} aria-describedby="add-from-releases-host-hint" />
    <p id="add-from-releases-host-hint" class="text-xs text-muted-foreground">Leave empty for {kind.defaultHost}; for a self-hosted server, give its URL.</p>
  </div>
  <div class="grid gap-2">
    <Label data-testid="add-from-releases-location-label" for="add-from-releases-location">Repository</Label>
    <Input id="add-from-releases-location" data-testid="add-from-releases-location" bind:value={draft.location} placeholder={kind.locationPlaceholder} />
  </div>
  <div class="grid gap-2">
    <Label data-testid="add-from-releases-token-label" for="add-from-releases-token">Token <span class="font-normal text-muted-foreground">(optional)</span></Label>
    <Input id="add-from-releases-token" data-testid="add-from-releases-token" bind:value={token} type="password" autocomplete="off" placeholder={kind.tokenPlaceholder} aria-describedby="add-from-releases-token-hint" />
    <p id="add-from-releases-token-hint" class="text-xs text-muted-foreground">Needed for a private repository. It belongs to this app: checked with the host before anything is stored, encrypted at rest and never shown again.</p>
  </div>
  <div class="grid gap-2">
    <Label data-testid="add-from-releases-asset-label" for="add-from-releases-asset">Asset pattern <span class="font-normal text-muted-foreground">(optional)</span></Label>
    <Input id="add-from-releases-asset" data-testid="add-from-releases-asset" bind:value={draft.asset} placeholder={`${draft.name || "my-app"}-*.tar.gz`} class="font-mono text-xs" aria-describedby="add-from-releases-asset-hint" />
    <p id="add-from-releases-asset-hint" class="text-xs text-muted-foreground">Use <code>*</code> as a wildcard. For a sealed app, include the node target and <code>.app.ntar</code> or <code>.app.ntar.gz</code>. Leave empty to take the release's only <code>.tar.gz</code>, <code>.zip</code> or <code>.luau</code>.</p>
  </div>
  <fieldset class="grid gap-2">
    <legend class="mb-2 text-sm font-medium">When should releases go live?</legend>
    {#each policies as choice (choice.value)}
      <label class="flex cursor-pointer items-start gap-3 rounded-md border p-3 text-sm has-checked:border-primary">
        <input data-testid={"add-from-releases-" + choice.id} type="radio" name="deployment-policy" value={choice.value} bind:group={draft.policy} required
          class="mt-1 accent-primary" aria-labelledby={"add-from-releases-" + choice.id + "-label"} aria-describedby={"add-from-releases-" + choice.id + "-hint"} />
        <span><span data-testid={"add-from-releases-" + choice.id + "-label"} id={"add-from-releases-" + choice.id + "-label"} class="font-medium">{choice.label}</span>
          <span id={"add-from-releases-" + choice.id + "-hint"} class="block text-muted-foreground">{choice.hint}</span>
        </span>
      </label>
    {/each}
  </fieldset>
  <Failure error={failure} variant="inline" testid="add-from-releases-form-failure" />
  <Dialog.Footer>
    {#if onback}
      <Button data-testid="add-from-releases-back" type="button" variant="ghost" class="sm:mr-auto" disabled={adding} onclick={() => onback?.({ ...draft })}><IconChevronLeft />Back</Button>
    {/if}
    {#if oncancel}
      <Button data-testid="add-from-releases-cancel" type="button" variant="outline" disabled={adding} onclick={oncancel}>Cancel</Button>
    {/if}
    <Button data-testid="add-from-releases-submit" type="submit" disabled={!ready || adding}>{adding ? "Checking…" : "Connect repository"}</Button>
  </Dialog.Footer>
</form>
