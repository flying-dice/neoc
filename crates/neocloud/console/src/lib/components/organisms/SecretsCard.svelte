<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import * as Card from "$lib/components/ui/card";
  import { Input } from "$lib/components/ui/input";
  import { slug } from "$lib/testid";
  import SecretRow from "../molecules/SecretRow.svelte";

  /** The app's secrets: names only (values are write-only), delete, and a form to set one. */
  let { secrets, busy, onset, ondelete }: {
    secrets: string[];
    busy: boolean;
    /** Resolves true when it was set, so the form can be cleared. */
    onset: (name: string, value: string) => Promise<boolean>;
    ondelete: (name: string) => void;
  } = $props();

  let name = $state("");
  let value = $state("");
  async function set(event: SubmitEvent) {
    event.preventDefault();
    if (await onset(name, value)) { name = ""; value = ""; }
  }
</script>

<Card.Root data-testid="secrets-card">
  <Card.Header>
    <Card.Title class="text-base">Secrets</Card.Title>
    <Card.Description>Apply on every node at once, without a new revision. Values are never shown again.</Card.Description>
  </Card.Header>
  <Card.Content class="space-y-3">
    <ul class="space-y-1">
      {#each secrets as secret (secret)}
        <SecretRow testid="secret-row-{slug(secret)}" name={secret} disabled={busy} ondelete={() => ondelete(secret)} />
      {/each}
      {#if secrets.length === 0}<li data-testid="secrets-empty" class="text-sm text-muted-foreground">No secrets.</li>{/if}
    </ul>
    <form data-testid="secrets-form" onsubmit={set} class="flex gap-2">
      <Input data-testid="secrets-name" bind:value={name} placeholder="NAME" class="w-48 font-mono text-xs" />
      <Input data-testid="secrets-value" bind:value type="password" placeholder="value" autocomplete="off" />
      <Button data-testid="secrets-set" type="submit" disabled={!name || !value || busy}>Set</Button>
    </form>
  </Card.Content>
</Card.Root>
