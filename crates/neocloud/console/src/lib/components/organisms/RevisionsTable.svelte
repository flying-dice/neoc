<script lang="ts">
  import { IconArrowBackUp, IconExternalLink, IconEye, IconFileZip, IconShieldCheck } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import * as Table from "$lib/components/ui/table";
  import Empty from "../atoms/Empty.svelte";
  import Surface from "../atoms/Surface.svelte";
  import StatusBadge from "../molecules/StatusBadge.svelte";
  import { ago, time } from "$lib/format";
  import { slug } from "$lib/testid";
  import { appUrl, projectHref } from "$lib/links";
  import type { Revision } from "$lib/types";

  /** Every revision of an app: make one live again, or preview it. `busy` is the revision being switched to. A revision whose rollback is held (it needs modules the app has lost) lists them and offers Accept and roll back; the live revision keeps serving until then. */
  let { app, revisions, loading = false, busy, onrollback, onaccept }: {
    app: string;
    revisions: Revision[];
    loading?: boolean;
    busy?: string;
    onrollback: (revision: string) => void;
    /** Grant the modules a held rollback needs and roll back. */
    onaccept: (revision: string) => void;
  } = $props();
</script>

<Surface testid="revisions-table">
  {#if revisions.length === 0}
    <Empty testid="revisions-empty">{loading ? "Loading…" : "No revisions yet."}</Empty>
  {:else}
    <Table.Root>
      <Table.Header><Table.Row><Table.Head>Revision</Table.Head><Table.Head>Label</Table.Head><Table.Head>Created</Table.Head><Table.Head /></Table.Row></Table.Header>
      <Table.Body>
        {#each revisions as revision (revision.id)}
          <Table.Row data-testid="revision-row-{slug(revision.id)}" data-live={revision.active} data-held={Boolean(revision.held)}>
            <Table.Cell data-testid="revision-row-{slug(revision.id)}-id" class="font-mono text-xs">
              {revision.id}
              {#if revision.active}<StatusBadge testid="revision-row-{slug(revision.id)}-live" class="ml-2 gap-1" tone="ok">live</StatusBadge>{/if}
              {#if revision.held}<StatusBadge testid="revision-row-{slug(revision.id)}-held" class="ml-2 gap-1" tone="warn">held</StatusBadge>{/if}
            </Table.Cell>
            <Table.Cell data-testid="revision-row-{slug(revision.id)}-label">
              {revision.label}
              {#if revision.release}
                {@const r = revision.release}
                <div class="mt-0.5 flex items-center gap-1.5 text-xs text-muted-foreground">
                  <a data-testid="revision-row-{slug(revision.id)}-release" href={projectHref(app, "releases")} class="flex items-center gap-1 hover:text-foreground" title="Built from this release's archive">
                    <IconFileZip class="size-3.5" /> release <span class="font-mono">{r.tag}</span>{#if r.asset} · <span class="font-mono">{r.asset}</span>{/if}
                  </a>
                  {#if r.web_url}<a data-testid="revision-row-{slug(revision.id)}-release-web" href={r.web_url} target="_blank" rel="noreferrer" class="hover:text-foreground" aria-label="Open release {r.tag}"><IconExternalLink class="size-3.5" /></a>{/if}
                </div>
              {/if}
              {#if revision.held}
                <p data-testid="revision-row-{slug(revision.id)}-held-note" class="mt-1 max-w-sm text-xs whitespace-normal text-muted-foreground">
                  Rolling back is waiting for approval: it needs modules this app has lost
                  ({#each revision.held as module, i (module)}{i > 0 ? ", " : ""}<code data-testid="revision-row-{slug(revision.id)}-held-module-{slug(module)}" class="font-semibold">{module}</code>{/each}). The live revision keeps running until you accept.
                </p>
              {/if}
            </Table.Cell>
            <Table.Cell data-testid="revision-row-{slug(revision.id)}-created" class="text-muted-foreground" title={time(revision.created_at)}>{ago(revision.created_at)}</Table.Cell>
            <Table.Cell class="space-x-1 text-right">
              <Button data-testid="revision-row-{slug(revision.id)}-preview" size="sm" variant="ghost" href={appUrl(app, revision.id)} target="_blank"><IconEye /> Preview</Button>
              {#if revision.held}
                <Button data-testid="revision-row-{slug(revision.id)}-accept" size="sm" disabled={busy !== undefined} onclick={() => onaccept(revision.id)}>
                  <IconShieldCheck /> {busy === revision.id ? "Rolling back…" : "Accept and roll back"}
                </Button>
              {:else if !revision.active}
                <Button data-testid="revision-row-{slug(revision.id)}-rollback" size="sm" variant="outline" disabled={busy !== undefined} onclick={() => onrollback(revision.id)}>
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
