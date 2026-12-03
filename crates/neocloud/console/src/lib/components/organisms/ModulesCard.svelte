<script lang="ts">
  import { IconPlus } from "@tabler/icons-svelte-runes";
  import * as Card from "$lib/components/ui/card";
  import { Button } from "$lib/components/ui/button";
  import ModuleRow from "../molecules/ModuleRow.svelte";
  import GrantRequestedNotice from "./GrantRequestedNotice.svelte";
  import GrantEventRow from "../molecules/GrantEventRow.svelte";
  import AddModuleDialog from "./AddModuleDialog.svelte";
  import RemoveModuleDialog from "./RemoveModuleDialog.svelte";
  import { slug } from "$lib/testid";
  import type { GrantEvent, ModuleGroup, ModuleView } from "$lib/types";

  /** The modules this app has: granted ones, and ones it asks for that are not granted yet. More are added from a searchable dialog. Zero trust: only what is granted can be required. */
  let { app, listed, available, pending, history = [], busy = false, ongrant, onrevoke, ongrantrequested, dialogOpen = false, query = "", removing = undefined }: {
    /** The app, named when a module is about to be removed. */
    app: string;
    listed: ModuleView[];
    /** The modules the dialog can add, by kind. */
    available: ModuleGroup[];
    /** Declared by the app and not granted. */
    pending: string[];
    /** The changes made to the app's modules, newest first, with who or what made each. */
    history?: GrantEvent[];
    /** A grant change is in flight: the controls wait. */
    busy?: boolean;
    ongrant: (module: string) => void;
    onrevoke: (module: string) => void;
    ongrantrequested: () => void;
    /** Whether the Add module dialog starts open. */
    dialogOpen?: boolean;
    /** The text the dialog's search starts with. */
    query?: string;
    /** The module whose removal the confirmation starts on. */
    removing?: ModuleView;
  } = $props();
  // svelte-ignore state_referenced_locally
  let open = $state(dialogOpen);
  // svelte-ignore state_referenced_locally
  let confirming = $state(removing);
  // svelte-ignore state_referenced_locally
  let asking = $state(removing !== undefined);
</script>

<Card.Root data-testid="modules-card">
  <Card.Header>
    <Card.Title data-testid="modules-card-title" class="text-base">Modules</Card.Title>
    <Card.Description>This app can use only these modules. Changes apply on every node at once.</Card.Description>
    <Card.Action><Button data-testid="modules-card-add" size="sm" variant="outline" onclick={() => (open = true)}><IconPlus />Add module</Button></Card.Action>
  </Card.Header>
  <Card.Content class="space-y-4">
    {#if pending.length > 0}<GrantRequestedNotice {pending} {busy} ongrant={ongrantrequested} />{/if}
    {#if listed.length > 0}
      <ul data-testid="modules-card-list" class="space-y-0.5">
        {#each listed as module (module.module)}
          <ModuleRow testid="module-row-{slug(module.module)}" {module} disabled={busy} ongrant={() => ongrant(module.module)} onrevoke={() => { confirming = module; asking = true; }} />
        {/each}
      </ul>
    {:else}<p data-testid="modules-card-empty" class="text-sm text-muted-foreground">No modules. This app can run only plain Luau.</p>{/if}
    <section data-testid="modules-history" aria-label="Module history">
      <h3 class="mb-1 text-xs font-medium tracking-wide text-muted-foreground uppercase">History</h3>
      {#if history.length > 0}
        <ul data-testid="modules-history-list" class="max-h-48 divide-y overflow-y-auto">
          {#each history as event, i (i)}<GrantEventRow {event} testid="grant-event-row-{i}" />{/each}
        </ul>
      {:else}<p data-testid="modules-history-empty" class="text-xs text-muted-foreground">No changes yet.</p>{/if}
    </section>
  </Card.Content>
</Card.Root>
<AddModuleDialog bind:open groups={available} {query} onadd={ongrant} />
{#if confirming}
  <RemoveModuleDialog bind:open={asking} {app} module={confirming.module} summary={confirming.summary} onconfirm={() => onrevoke(confirming!.module)} />
{/if}
