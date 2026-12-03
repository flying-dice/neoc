<script lang="ts">
  import { IconPlus, IconRocket } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import * as Card from "$lib/components/ui/card";
  import VarRow from "../molecules/VarRow.svelte";

  /** The revision's variables: edit them, then save, which deploys a new revision with the same code. */
  let { vars, dirty, busy, canSave, onedit, onremove, onadd, onsave }: {
    vars: [string, string][];
    dirty: boolean;
    busy: boolean;
    /** False until the live bundle has loaded. */
    canSave: boolean;
    onedit: (index: number, pair: [string, string]) => void;
    onremove: (index: number) => void;
    onadd: () => void;
    onsave: () => void;
  } = $props();
</script>

<Card.Root data-testid="vars-card">
  <Card.Header>
    <Card.Title class="text-base">Variables</Card.Title>
    <Card.Description>Part of the revision: saving deploys a new one with the same code.</Card.Description>
  </Card.Header>
  <Card.Content class="space-y-2">
    {#each vars as pair, i (i)}
      <VarRow testid="var-row-{pair[0] || i}" name={pair[0]} value={pair[1]} onname={(n) => onedit(i, [n, pair[1]])} onvalue={(v) => onedit(i, [pair[0], v])} onremove={() => onremove(i)} />
    {/each}
    {#if vars.length === 0}<p data-testid="vars-empty" class="text-sm text-muted-foreground">No variables.</p>{/if}
    <div class="flex gap-2 pt-2">
      <Button data-testid="vars-add" variant="outline" size="sm" onclick={onadd}><IconPlus /> Add</Button>
      <Button data-testid="vars-save" size="sm" disabled={!dirty || busy || !canSave} onclick={onsave}><IconRocket /> Save and deploy</Button>
    </div>
  </Card.Content>
</Card.Root>
