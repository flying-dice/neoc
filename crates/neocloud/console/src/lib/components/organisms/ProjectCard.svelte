<script lang="ts">
  import { IconArrowUpCircle, IconCode, IconKey, IconPlayerPlay, IconShieldExclamation, IconTerminal2 } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import AppAvatar from "../atoms/AppAvatar.svelte";
  import SourceIcon from "../atoms/SourceIcon.svelte";
  import ProjectChips from "../molecules/ProjectChips.svelte";
  import StatusBadge from "../molecules/StatusBadge.svelte";
  import { ago, plural } from "$lib/format";
  import { appUrl, projectHref } from "$lib/links";
  import type { ProjectView } from "$lib/types";

  /** A project on the projects page: its state, where it came from, what it holds, and shortcuts into it. */
  let { project }: { project: ProjectView } = $props();
  const live = $derived(Boolean(project.revision));
</script>

<article class="group relative flex flex-col gap-4 rounded-xl border bg-card p-4 transition duration-200 hover:-translate-y-0.5 hover:border-primary/50 hover:shadow-xl hover:shadow-primary/10">
  <div class="flex items-start gap-3">
    <AppAvatar name={project.name} size="lg" />
    <div class="min-w-0 flex-1">
      <h3 class="truncate leading-tight font-semibold">
        <a href={projectHref(project.name)} class="after:absolute after:inset-0 after:content-['']">{project.name}</a>
      </h3>
      <p class="truncate text-xs text-muted-foreground">
        {#if project.source?.live}{project.source.live}{" · "}{/if}{#if live}deployed {ago(project.deployed_at)} · <span class="font-mono">{project.revision?.slice(0, 8)}</span>{:else}Not deployed yet{/if}
      </p>
    </div>
    <StatusBadge variant={live ? "outline" : "secondary"} tone={live ? "ok" : "idle"} class="gap-1">{live ? "Live" : "Draft"}</StatusBadge>
  </div>
  {#if project.source}
    {@const src = project.source}
    <a href={projectHref(project.name, "releases")} class="relative z-10 -mt-1 flex items-center gap-1.5 truncate text-xs text-muted-foreground hover:text-foreground">
      <SourceIcon kind={src.kind} class="size-3.5 shrink-0" />
      <span class="truncate">{src.location}{#if src.live_asset}{" · "}{src.live_asset}{/if}</span>
      {#if src.sync_error}<Badge variant="destructive" class="h-4 px-1 text-[10px]">sync failed</Badge>
      {:else if project.updateAvailable}<Badge class="h-4 gap-0.5 bg-amber-500/15 px-1 text-[10px] text-amber-700 dark:text-amber-300"><IconArrowUpCircle class="size-3" />{src.latest}</Badge>{/if}
    </a>
  {/if}
  {#if project.pendingModules.length > 0 || project.heldRelease}
    <div class="relative z-10 flex flex-wrap gap-1.5">
      {#if project.pendingModules.length > 0}
        <a href={projectHref(project.name, "environment")} title={project.pendingModules.join(", ")}>
          <Badge class="gap-1 bg-amber-500/15 text-amber-800 dark:text-amber-300"><IconShieldExclamation />{plural(project.pendingModules.length, "module")} to grant</Badge>
        </a>
      {/if}
      {#if project.heldRelease}
        <a href={projectHref(project.name, "releases")} title={project.source?.extra.join(", ")}>
          <Badge class="gap-1 bg-amber-500/15 text-amber-800 dark:text-amber-300"><IconShieldExclamation />{project.heldRelease} needs approval</Badge>
        </a>
      {/if}
    </div>
  {/if}
  <ProjectChips {project} />
  <div class="relative z-10 flex items-center gap-1 border-t pt-3 text-xs">
    <Button size="sm" variant="ghost" class="h-7 px-2" href={projectHref(project.name, "code")}><IconCode /> Code</Button>
    <Button size="sm" variant="ghost" class="h-7 px-2" href={projectHref(project.name, "kv")}><IconKey /> Data</Button>
    <Button size="sm" variant="ghost" class="h-7 px-2" href={projectHref(project.name, "logs")}><IconTerminal2 /> Logs</Button>
    <Button size="sm" variant="ghost" class="ml-auto h-7 px-2 text-primary" href={appUrl(project.name)} target="_blank">
      <IconPlayerPlay /> Open
    </Button>
  </div>
</article>
