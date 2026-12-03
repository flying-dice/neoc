<script lang="ts">
  import { IconArrowRight, IconArrowUpCircle, IconFileZip, IconShieldExclamation } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import * as Card from "$lib/components/ui/card";
  import SourceIcon from "../atoms/SourceIcon.svelte";
  import StatusBadge from "../molecules/StatusBadge.svelte";
  import { ago } from "$lib/format";
  import { projectHref } from "$lib/links";
  import type { CatalogApp } from "$lib/types";

  /** Who an app's releases come from, and what of them is live: the identity header, the description and the live line. */
  let { view, hostLabel }: { view: CatalogApp; hostLabel: string } = $props();
  const liveRelease = $derived(view.releases.find((r) => r.live));
  /** The newest release waiting for the person to accept its extra modules. */
  const held = $derived(view.releases.find((r) => r.needs_approval));
</script>

<Card.Header data-testid="source-summary">
  <Card.Title data-testid="source-location" class="flex items-center gap-2 text-base">
    <SourceIcon kind={view.kind} class="size-5" testid="source-kind" />
    {view.location}
  </Card.Title>
  <Card.Description data-testid="source-host">
    {view.source_title ?? "Releases"} on {hostLabel}
    · {view.token ? (view.who ?? "token stored") : "no token"}
    {#if view.synced_at}· synced {ago(view.synced_at)}{/if}
    {#if view.polling_secs}· checked every {view.polling_secs} s{/if}
  </Card.Description>
</Card.Header>
<Card.Content class="space-y-4 pb-0">
  {#if view.description}<p class="text-sm">{view.title ? `${view.title}: ` : ""}{view.description}</p>{/if}
  <div data-testid="source-live" class="flex flex-wrap items-center gap-2 text-sm">
    Live:
    {#if liveRelease}
      <StatusBadge testid="source-live-tag" class="gap-1 font-mono" tone="ok">{liveRelease.tag}</StatusBadge>
      <IconArrowRight class="size-3.5 text-muted-foreground" />
      <span class="flex items-center gap-1 font-mono text-xs"><IconFileZip class="size-3.5 text-muted-foreground" />{liveRelease.asset}</span>
      <IconArrowRight class="size-3.5 text-muted-foreground" />
      <a data-testid="source-live-revision" class="font-mono text-xs underline" href={projectHref(view.app, "deployments")} title="The revision it became">{liveRelease.revision?.slice(0, 8)}</a>
    {:else}<span data-testid="source-live-none" class="text-muted-foreground">nothing yet</span>{/if}
    {#if view.update_available && view.latest}
      <Badge data-testid="source-update" class="gap-1 bg-amber-500/15 text-amber-700 dark:text-amber-300"><IconArrowUpCircle class="size-3.5" />{view.latest} available</Badge>
    {/if}
    {#if held}
      <Badge data-testid="source-held" class="gap-1 bg-amber-500/15 text-amber-800 dark:text-amber-300"><IconShieldExclamation class="size-3.5" />{held.tag} needs approval</Badge>
    {/if}
  </div>
</Card.Content>
