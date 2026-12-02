<script lang="ts">
  import { IconArrowBackUp, IconExternalLink, IconEye, IconFileZip } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import * as Table from "$lib/components/ui/table";
  import Empty from "../atoms/Empty.svelte";
  import Surface from "../atoms/Surface.svelte";
  import StatusBadge from "../molecules/StatusBadge.svelte";
  import { ago, time } from "$lib/format";
  import { appUrl, projectHref } from "$lib/links";
  import type { Revision } from "$lib/types";

  /** Every revision of an app: make one live again, or preview it. `busy` is the revision being switched to. */
  let { app, revisions, loading = false, busy, onrollback }: {
    app: string;
    revisions: Revision[];
    loading?: boolean;
    busy?: string;
    onrollback: (revision: string) => void;
  } = $props();
</script>

<Surface>
  {#if revisions.length === 0}
    <Empty>{loading ? "Loading…" : "No revisions yet."}</Empty>
  {:else}
    <Table.Root>
      <Table.Header><Table.Row><Table.Head>Revision</Table.Head><Table.Head>Label</Table.Head><Table.Head>Created</Table.Head><Table.Head /></Table.Row></Table.Header>
      <Table.Body>
        {#each revisions as revision (revision.id)}
          <Table.Row>
            <Table.Cell class="font-mono text-xs">
              {revision.id}
              {#if revision.active}<StatusBadge class="ml-2 gap-1" tone="ok">live</StatusBadge>{/if}
            </Table.Cell>
            <Table.Cell>
              {revision.label}
              {#if revision.release}
                {@const r = revision.release}
                <div class="mt-0.5 flex items-center gap-1.5 text-xs text-muted-foreground">
                  <a href={projectHref(app, "releases")} class="flex items-center gap-1 hover:text-foreground" title="Built from this release's archive">
                    <IconFileZip class="size-3.5" /> release <span class="font-mono">{r.tag}</span>{#if r.asset} · <span class="font-mono">{r.asset}</span>{/if}
                  </a>
                  {#if r.web_url}<a href={r.web_url} target="_blank" rel="noreferrer" class="hover:text-foreground" aria-label="Open release {r.tag}"><IconExternalLink class="size-3.5" /></a>{/if}
                </div>
              {/if}
            </Table.Cell>
            <Table.Cell class="text-muted-foreground" title={time(revision.created_at)}>{ago(revision.created_at)}</Table.Cell>
            <Table.Cell class="space-x-1 text-right">
              <Button size="sm" variant="ghost" href={appUrl(app, revision.id)} target="_blank"><IconEye /> Preview</Button>
              {#if !revision.active}
                <Button size="sm" variant="outline" disabled={busy !== undefined} onclick={() => onrollback(revision.id)}>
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
