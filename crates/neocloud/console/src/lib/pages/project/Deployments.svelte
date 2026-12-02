<script lang="ts">
  import { IconArrowBackUp, IconEye } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import * as Table from "$lib/components/ui/table";
  import Page from "$lib/components/app/Page.svelte";
  import Surface from "$lib/components/app/Surface.svelte";
  import Failure from "$lib/components/app/Failure.svelte";
  import Empty from "$lib/components/app/Empty.svelte";
  import { activeApp } from "$lib/active.svelte";
  import { api, message } from "$lib/api";
  import { ago, time } from "$lib/format";

  let { app }: { app: string } = $props();
  const live = activeApp(() => app);
  let failure = $state<string>();
  let busy = $state<string>();

  async function rollback(revision: string) {
    busy = revision;
    failure = undefined;
    try {
      await api(`/api/apps/${app}/rollback`, { method: "POST", json: { revision } });
      await live.reload();
    } catch (e) {
      failure = message(e);
    } finally {
      busy = undefined;
    }
  }
</script>

<Page title="Deployments" description="Every revision is kept. Make any of them live again, or preview one without changing what visitors get.">
  <Failure error={failure ?? live.error} />
  <Surface>
    {#if live.revisions.length === 0}
      <Empty>{live.loading ? "Loading…" : "No revisions yet."}</Empty>
    {:else}
      <Table.Root>
        <Table.Header><Table.Row><Table.Head>Revision</Table.Head><Table.Head>Label</Table.Head><Table.Head>Created</Table.Head><Table.Head /></Table.Row></Table.Header>
        <Table.Body>
          {#each live.revisions as revision (revision.id)}
            <Table.Row>
              <Table.Cell class="font-mono text-xs">
                {revision.id}
                {#if revision.active}<Badge class="ml-2 gap-1" variant="outline"><span class="size-1.5 rounded-full bg-emerald-500"></span>live</Badge>{/if}
              </Table.Cell>
              <Table.Cell>{revision.label}</Table.Cell>
              <Table.Cell class="text-muted-foreground" title={time(revision.created_at)}>{ago(revision.created_at)}</Table.Cell>
              <Table.Cell class="space-x-1 text-right">
                <Button size="sm" variant="ghost" href={`/apps/${app}@${revision.id}/`} target="_blank"><IconEye /> Preview</Button>
                {#if !revision.active}
                  <Button size="sm" variant="outline" disabled={busy !== undefined} onclick={() => rollback(revision.id)}>
                    <IconArrowBackUp /> {busy === revision.id ? "Switching…" : "Make live"}
                  </Button>
                {/if}
              </Table.Cell>
            </Table.Row>
          {/each}
        </Table.Body>
      </Table.Root>
    {/if}
  </Surface>
</Page>
