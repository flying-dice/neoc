<script lang="ts">
  import { IconPlus, IconRocket, IconTrash } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import * as Card from "$lib/components/ui/card";
  import { Input } from "$lib/components/ui/input";
  import Page from "$lib/components/app/Page.svelte";
  import Failure from "$lib/components/app/Failure.svelte";
  import { activeApp } from "$lib/active.svelte";
  import { api, message } from "$lib/api";
  import { poll } from "$lib/poll.svelte";

  let { app }: { app: string } = $props();
  const live = activeApp(() => app);
  const secrets = poll<{ secrets: string[] }>(() => `/api/apps/${app}/secrets`, 10_000);

  let vars = $state<[string, string][]>([]);
  let base = $state<string>();
  let dirty = $state(false);
  $effect(() => {
    if (live.bundle && live.active && live.active.id !== base && !dirty) {
      vars = Object.entries(live.bundle.vars);
      base = live.active.id;
    }
  });

  let failure = $state<string>();
  let busy = $state(false);
  let secretName = $state("");
  let secretValue = $state("");

  async function run(task: () => Promise<unknown>) {
    busy = true;
    failure = undefined;
    try { await task(); } catch (e) { failure = message(e); } finally { busy = false; }
  }
  const saveVars = () => run(async () => {
    const bundle = live.bundle!;
    await api(`/api/apps/${app}/deployments`, {
      method: "POST",
      json: { label: "variables changed", entry: bundle.entry, files: bundle.files, crons: bundle.crons, queues: bundle.queues, vars: Object.fromEntries(vars.filter(([k]) => k.trim())) },
    });
    dirty = false;
    await live.reload();
  });
  const setSecret = (event: SubmitEvent) => {
    event.preventDefault();
    return run(async () => {
      await api(`/api/apps/${app}/secrets/${secretName}`, { method: "PUT", json: { value: secretValue } });
      secretName = "";
      secretValue = "";
      await secrets.reload();
    });
  };
  const deleteSecret = (name: string) => run(async () => {
    await api(`/api/apps/${app}/secrets/${name}`, { method: "DELETE" });
    await secrets.reload();
  });
</script>

<Page title="Environment" description="What require(&quot;neocloud:env&quot;).get(name) returns: variables ship with each revision, secrets are write-only and encrypted at rest.">
  <Failure error={failure ?? live.error ?? secrets.error} />
  <div class="grid gap-4 xl:grid-cols-2">
    <Card.Root>
      <Card.Header>
        <Card.Title class="text-base">Variables</Card.Title>
        <Card.Description>Part of the revision: saving deploys a new one with the same code.</Card.Description>
      </Card.Header>
      <Card.Content class="space-y-2">
        {#each vars as pair, i (i)}
          <div class="flex gap-2">
            <Input value={pair[0]} oninput={(e) => { vars[i] = [e.currentTarget.value, pair[1]]; dirty = true; }} placeholder="NAME" class="w-48 font-mono text-xs" />
            <Input value={pair[1]} oninput={(e) => { vars[i] = [pair[0], e.currentTarget.value]; dirty = true; }} placeholder="value" class="font-mono text-xs" />
            <Button size="icon" variant="ghost" aria-label="Remove" onclick={() => { vars.splice(i, 1); dirty = true; }}><IconTrash /></Button>
          </div>
        {/each}
        {#if vars.length === 0}<p class="text-sm text-muted-foreground">No variables.</p>{/if}
        <div class="flex gap-2 pt-2">
          <Button variant="outline" size="sm" onclick={() => { vars.push(["", ""]); dirty = true; }}><IconPlus /> Add</Button>
          <Button size="sm" disabled={!dirty || busy || !live.bundle} onclick={saveVars}><IconRocket /> Save and deploy</Button>
        </div>
      </Card.Content>
    </Card.Root>
    <Card.Root>
      <Card.Header>
        <Card.Title class="text-base">Secrets</Card.Title>
        <Card.Description>Apply on every node at once, without a new revision. Values are never shown again.</Card.Description>
      </Card.Header>
      <Card.Content class="space-y-3">
        <ul class="space-y-1">
          {#each secrets.data?.secrets ?? [] as name (name)}
            <li class="flex items-center gap-2 rounded-md px-2 py-1 hover:bg-muted">
              <Badge variant="secondary">secret</Badge><code class="text-sm">{name}</code>
              <Button size="icon" variant="ghost" class="ml-auto size-7" aria-label="Delete {name}" disabled={busy} onclick={() => deleteSecret(name)}><IconTrash /></Button>
            </li>
          {/each}
          {#if (secrets.data?.secrets ?? []).length === 0}<li class="text-sm text-muted-foreground">No secrets.</li>{/if}
        </ul>
        <form onsubmit={setSecret} class="flex gap-2">
          <Input bind:value={secretName} placeholder="NAME" class="w-48 font-mono text-xs" />
          <Input bind:value={secretValue} type="password" placeholder="value" autocomplete="off" />
          <Button type="submit" disabled={!secretName || !secretValue || busy}>Set</Button>
        </form>
      </Card.Content>
    </Card.Root>
  </div>
</Page>
