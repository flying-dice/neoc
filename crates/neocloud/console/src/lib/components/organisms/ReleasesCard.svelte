<script lang="ts">
  import { IconArrowRight, IconExternalLink, IconEye, IconFileZip, IconRocket, IconShieldCheck } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import * as Card from "$lib/components/ui/card";
  import * as Table from "$lib/components/ui/table";
  import Empty from "../atoms/Empty.svelte";
  import type { Tone } from "../atoms/StatusDot.svelte";
  import StatusBadge from "../molecules/StatusBadge.svelte";
  import { ago, time } from "$lib/format";
  import { appUrl, projectHref } from "$lib/links";
  import { slug } from "$lib/testid";
  import type { CatalogRelease, ReleaseAction, ReleaseRow } from "$lib/types";

  /** The source's releases: archive, the revision each became, its status, and Preview / Deploy; a release held for approval lists the extra modules it asks for and offers Accept and deploy instead. */
  let { app, sourceTitle, releases, busy, ondeploy, onaccept }: {
    app: string;
    sourceTitle: string | null;
    /** The releases with what each may do, decided by the page's controller. */
    releases: ReleaseRow[];
    /** What is in progress, if anything. */
    busy?: ReleaseAction;
    ondeploy: (release: CatalogRelease, action: "deploy" | "preview") => void;
    /** Grant the held release's extra modules and deploy it. */
    onaccept: (release: CatalogRelease) => void;
  } = $props();

  const statusTone: Record<string, Tone> = { deployed: "ok", preview: "info", available: "warn", "needs-approval": "warn", superseded: "idle", building: "busy", failed: "error", "no-asset": "idle" };
  const statusLabel: Record<string, string> = { deployed: "deployed", preview: "preview", available: "available", "needs-approval": "needs approval", superseded: "superseded", building: "building…", failed: "failed", "no-asset": "no archive" };
  const building = (action: "deploy" | "preview" | "accept", release: ReleaseRow) => busy?.kind === action && busy.tag === release.tag;
</script>

<Card.Root data-testid="releases-card">
  <Card.Header><Card.Title class="text-base">Releases</Card.Title></Card.Header>
  <Card.Content>
    {#if releases.length === 0}
      <Empty testid="releases-empty">No releases yet. Attach an app archive to a release in the configured repository.</Empty>
    {:else}
      <Table.Root>
        <Table.Header><Table.Row><Table.Head>Release</Table.Head><Table.Head>Archive</Table.Head><Table.Head class="w-6" /><Table.Head>Revision</Table.Head><Table.Head>Status</Table.Head><Table.Head /></Table.Row></Table.Header>
        <Table.Body>
          {#each releases as release (release.tag)}
            <Table.Row data-testid="releases-row-{slug(release.tag)}" data-status={release.status}>
              <Table.Cell>
                <div class="flex items-center gap-1.5">
                  <span data-testid="releases-row-{slug(release.tag)}-tag" class="font-mono text-xs font-medium">{release.tag}</span>
                  {#if release.prerelease}<Badge data-testid="releases-row-{slug(release.tag)}-prerelease" variant="secondary">prerelease</Badge>{/if}
                  {#if release.web_url}<a data-testid="releases-row-{slug(release.tag)}-web" href={release.web_url} target="_blank" rel="noreferrer" class="text-muted-foreground hover:text-foreground" aria-label="Open release {release.tag} on {sourceTitle}" title="Open on {sourceTitle}"><IconExternalLink class="size-3.5" /></a>{/if}
                </div>
                <div class="text-xs text-muted-foreground">
                  {#if release.name !== release.tag}{release.name}{" · "}{/if}{release.published_at ? `published ${ago(release.published_at)}` : ""}
                </div>
              </Table.Cell>
              <Table.Cell>
                {#if release.asset}
                  <div data-testid="releases-row-{slug(release.tag)}-asset" class="flex items-center gap-1 font-mono text-xs"><IconFileZip class="size-3.5 shrink-0 text-muted-foreground" />{release.asset}</div>
                  <div class="text-xs text-muted-foreground">{[release.size, release.version ? `manifest ${release.version}` : ""].filter(Boolean).join(" · ")}</div>
                {:else}<span data-testid="releases-row-{slug(release.tag)}-no-asset" class="text-xs text-muted-foreground">no archive for this app</span>{/if}
              </Table.Cell>
              <Table.Cell class="px-0 text-muted-foreground">{#if release.revision}<IconArrowRight class="size-3.5" />{/if}</Table.Cell>
              <Table.Cell>
                {#if release.revision}
                  <div class="flex items-center gap-1.5">
                    <a data-testid="releases-row-{slug(release.tag)}-revision" class="font-mono text-xs underline" href={projectHref(app, "deployments")}>{release.revision.slice(0, 8)}</a>
                    {#if release.live}<StatusBadge testid="releases-row-{slug(release.tag)}-live" class="gap-1" tone="ok">live</StatusBadge>{/if}
                  </div>
                  {#if release.built_at}<div class="text-xs text-muted-foreground" title={time(release.built_at)}>built {ago(release.built_at)}</div>{/if}
                {:else}<span class="text-xs text-muted-foreground">not built</span>{/if}
              </Table.Cell>
              <Table.Cell>
                <StatusBadge testid="releases-row-{slug(release.tag)}-status" class="gap-1" tone={statusTone[release.status]}>{statusLabel[release.status]}</StatusBadge>
                {#if release.error}<p data-testid="releases-row-{slug(release.tag)}-error" class="mt-1 max-w-sm text-xs whitespace-normal text-destructive">{release.error}</p>{/if}
                {#if release.status === "superseded"}
                  <p data-testid="releases-row-{slug(release.tag)}-superseded" class="mt-1 max-w-sm text-xs whitespace-normal text-muted-foreground">A newer release is waiting for approval instead. You can still deploy this one by hand.</p>
                {/if}
                {#if release.needs_approval}
                  <div data-testid="releases-row-{slug(release.tag)}-held" class="mt-1.5 max-w-sm space-y-1 text-xs whitespace-normal">
                    <p class="text-muted-foreground">Asks for modules this app has not been granted. The live version keeps running until you accept.</p>
                    <ul class="space-y-0.5">
                      {#each release.extraModules as extra (extra.module)}
                        <li data-testid="releases-row-{slug(release.tag)}-held-module-{slug(extra.module)}"><code class="font-semibold">{extra.module}</code>{#if extra.summary}<span class="text-muted-foreground">: {extra.summary}</span>{/if}</li>
                      {/each}
                    </ul>
                  </div>
                {/if}
              </Table.Cell>
              <Table.Cell class="space-x-1 text-right whitespace-nowrap">
                {#if release.revision}<Button data-testid="releases-row-{slug(release.tag)}-open" size="sm" variant="ghost" href={appUrl(app, release.revision)} target="_blank"><IconEye /> Open</Button>{/if}
                {#if release.canDeploy && release.needs_approval}
                  <Button data-testid="releases-row-{slug(release.tag)}-accept" size="sm" disabled={busy !== undefined} onclick={() => onaccept(release)}>
                    <IconShieldCheck /> {building("accept", release) ? "Deploying…" : "Accept and deploy"}
                  </Button>
                {:else if release.canDeploy}
                  {#if release.canPreview}
                    <Button data-testid="releases-row-{slug(release.tag)}-preview" size="sm" variant="ghost" disabled={busy !== undefined} onclick={() => ondeploy(release, "preview")}>{building("preview", release) ? "Building…" : "Preview"}</Button>
                  {/if}
                  <Button data-testid="releases-row-{slug(release.tag)}-deploy" size="sm" variant="outline" disabled={busy !== undefined} onclick={() => ondeploy(release, "deploy")}>
                    <IconRocket /> {building("deploy", release) ? "Deploying…" : "Deploy"}
                  </Button>
                {/if}
              </Table.Cell>
            </Table.Row>
          {/each}
        </Table.Body>
      </Table.Root>
    {/if}
  </Card.Content>
</Card.Root>
