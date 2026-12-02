<script lang="ts">
  import { IconPlus } from "@tabler/icons-svelte-runes";
  import * as Card from "$lib/components/ui/card";
  import { Button } from "$lib/components/ui/button";
  import ModuleRow from "../molecules/ModuleRow.svelte";
  import GrantRequestedNotice from "./GrantRequestedNotice.svelte";
  import AddModuleDialog from "./AddModuleDialog.svelte";
  import type { ModuleGroup, ModuleView } from "$lib/types";

  /** The modules this app has: granted ones, and ones it asks for that are not granted yet. More are added from a searchable dialog. Zero trust: only what is granted can be required. */
  let { listed, available, pending, busy = false, ongrant, onrevoke, ongrantrequested, dialogOpen = false, query = "" }: {
    listed: ModuleView[];
    /** The modules the dialog can add, by kind. */
    available: ModuleGroup[];
    /** Declared by the app and not granted. */
    pending: string[];
    /** A grant change is in flight: the controls wait. */
    busy?: boolean;
    ongrant: (module: string) => void;
    onrevoke: (module: string) => void;
    ongrantrequested: () => void;
    /** Whether the Add module dialog starts open. */
    dialogOpen?: boolean;
    /** The text the dialog's search starts with. */
    query?: string;
  } = $props();
  // svelte-ignore state_referenced_locally
  let open = $state(dialogOpen);
</script>

<Card.Root>
  <Card.Header>
    <Card.Title class="text-base">Modules</Card.Title>
    <Card.Description>This app can use only these modules. Changes apply on every node at once.</Card.Description>
    <Card.Action><Button size="sm" variant="outline" onclick={() => (open = true)}><IconPlus />Add module</Button></Card.Action>
  </Card.Header>
  <Card.Content class="space-y-4">
    {#if pending.length > 0}<GrantRequestedNotice {pending} {busy} ongrant={ongrantrequested} />{/if}
    {#if listed.length > 0}
      <ul class="space-y-0.5">
        {#each listed as module (module.module)}
          <ModuleRow {module} disabled={busy} ongrant={() => ongrant(module.module)} onrevoke={() => onrevoke(module.module)} />
        {/each}
      </ul>
    {:else}<p class="text-sm text-muted-foreground">No modules. This app can run only plain Luau.</p>{/if}
  </Card.Content>
</Card.Root>
<AddModuleDialog bind:open groups={available} {query} onadd={ongrant} />
