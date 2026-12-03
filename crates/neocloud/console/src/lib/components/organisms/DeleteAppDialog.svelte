<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import * as Dialog from "$lib/components/ui/dialog";
  import { Input } from "$lib/components/ui/input";
  import Failure from "../atoms/Failure.svelte";

  /** Asks before an app is deleted for good: say what goes, and confirm by typing the app's name. When other apps bind what the app shares the node refuses, and the dialog says so and offers to delete anyway. */
  let { open = $bindable(false), app, busy = false, failure, blocked, onconfirm }: {
    open?: boolean;
    app: string;
    /** The deletion is in flight. */
    busy?: boolean;
    /** Why it failed, when the node answered with an error. */
    failure?: string;
    /** The node refused because other apps bind resources this app shares: what it said. */
    blocked?: string;
    onconfirm: (force: boolean) => void;
  } = $props();

  let typed = $state("");
  $effect(() => { if (open) typed = ""; });
  const matches = $derived(typed === app);
</script>

<Dialog.Root bind:open>
  <Dialog.Content data-testid="delete-app-dialog" class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={(event) => { event.preventDefault(); if (matches && !busy) onconfirm(false); }}>
      <Dialog.Header>
        <Dialog.Title data-testid="delete-app-dialog-title">Delete {app}?</Dialog.Title>
        <Dialog.Description data-testid="delete-app-dialog-message">
          This removes <code class="font-semibold">{app}</code> from every node, with its revisions, grants, secrets, logs, key-value data, SQL database, queues and release source. It can't be undone.
        </Dialog.Description>
      </Dialog.Header>
      {#if blocked}
        <p data-testid="delete-app-dialog-blocked" role="alert" class="rounded-md border border-destructive/30 bg-destructive/5 px-3 py-2 text-sm text-destructive">{blocked}</p>
      {/if}
      <div class="grid gap-2">
        <label for="delete-app-name" class="text-sm">Type <code class="font-semibold">{app}</code> to confirm</label>
        <Input id="delete-app-name" data-testid="delete-app-dialog-name" bind:value={typed} autocomplete="off" placeholder={app} />
      </div>
      <Failure error={blocked ? undefined : failure} variant="inline" testid="delete-app-dialog-failure" />
      <Dialog.Footer>
        <Button data-testid="delete-app-dialog-cancel" type="button" variant="outline" onclick={() => (open = false)}>Cancel</Button>
        {#if blocked}
          <Button data-testid="delete-app-dialog-force" type="button" variant="destructive" disabled={!matches || busy} onclick={() => onconfirm(true)}>{busy ? "Deleting…" : "Delete anyway"}</Button>
        {:else}
          <Button data-testid="delete-app-dialog-confirm" type="submit" variant="destructive" disabled={!matches || busy}>{busy ? "Deleting…" : `Delete ${app}`}</Button>
        {/if}
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
