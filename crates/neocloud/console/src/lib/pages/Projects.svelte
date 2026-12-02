<script lang="ts">
  import {
    IconClock, IconCode, IconHistory, IconKey, IconLock, IconPlayerPlay, IconPlus, IconSearch, IconServer2, IconStack2,
    IconTable, IconTerminal2, IconWorld,
  } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Skeleton } from "$lib/components/ui/skeleton";
  import Chip from "$lib/components/app/Chip.svelte";
  import LogoMark from "$lib/components/app/LogoMark.svelte";
  import Wordmark from "$lib/components/app/Wordmark.svelte";
  import { api, message } from "$lib/api";
  import { ago, mib, plural } from "$lib/format";
  import { poll } from "$lib/poll.svelte";
  import { projectHref } from "$lib/route.svelte";
  import type { Cluster, Project } from "$lib/types";

  const cluster = poll<Cluster>(() => "/api/cluster", 3000);
  const projects = poll<{ projects: Project[] }>(() => "/api/projects", 5000);
  const templates = poll<{ templates: string[] }>(() => "/api/templates", 60_000);

  let query = $state("");
  const shown = $derived((projects.data?.projects ?? []).filter((p) => p.name.includes(query.trim().toLowerCase())));

  let name = $state("");
  let template = $state("hello");
  let failure = $state<string>();
  let creating = $state(false);
  async function create(event: SubmitEvent) {
    event.preventDefault();
    failure = undefined;
    creating = true;
    try {
      await api(`/api/apps/${name}/init`, { method: "POST", json: { template } });
      window.location.hash = projectHref(name, "code");
    } catch (e) {
      failure = message(e);
    } finally {
      creating = false;
    }
  }

  const memory = (loaded: Cluster["nodes"][number]["loaded"]) => Object.values(loaded).reduce((sum, app) => sum + app.memory_bytes, 0);
</script>

<div class="flex flex-col gap-6 px-4 py-4 lg:px-6">
  <section class="relative overflow-hidden rounded-2xl border border-white/10 bg-gradient-to-br from-[#241a5c] via-[#150f33] to-[#0a0820] p-6 text-white shadow-lg lg:p-8">
    <div class="pointer-events-none absolute -top-24 -right-16 size-96 rounded-full bg-fuchsia-600/25 blur-3xl"></div>
    <div class="pointer-events-none absolute -bottom-32 left-1/3 size-80 rounded-full bg-orange-500/15 blur-3xl"></div>
    <div class="relative flex flex-wrap items-center gap-6">
      <LogoMark class="size-20 drop-shadow-[0_0_24px_rgba(255,154,60,0.45)]" />
      <div class="min-w-0 flex-1 space-y-2">
        <h1><Wordmark class="text-3xl lg:text-4xl" /></h1>
        <p class="max-w-xl text-sm text-white/70">
          Hot-deploy Luau apps onto the neoc VM, then see everything they hold: code, revisions, key-value and SQL data, queues and logs.
        </p>
      </div>
    </div>
    <div class="relative mt-6 flex flex-wrap gap-2">
      {#if cluster.error}<span class="text-sm text-red-300">Cluster unavailable: {cluster.error}</span>{/if}
      {#if !cluster.data && !cluster.error}
        {#each [0, 1, 2] as i (i)}<Skeleton class="h-9 w-44 bg-white/10" />{/each}
      {/if}
      {#each cluster.data?.nodes ?? [] as node (node.name)}
        <a href="#/cluster" class="flex items-center gap-2 rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs backdrop-blur transition hover:bg-white/10">
          <span class="size-2 rounded-full {node.healthy ? 'bg-emerald-400 shadow-[0_0_8px_var(--color-emerald-400)]' : 'bg-red-400'}"></span>
          <IconServer2 class="size-3.5 text-white/60" />
          <span class="font-medium">{node.name}</span>
          <span class="text-white/60">{plural(Object.keys(node.loaded).length, "app")} loaded · {mib(memory(node.loaded))}</span>
        </a>
      {/each}
    </div>
  </section>

  <div class="flex flex-wrap items-center gap-3">
    <h2 class="text-lg font-semibold">Projects</h2>
    <Badge variant="secondary">{projects.data?.projects.length ?? "…"}</Badge>
    <div class="relative ml-auto w-full max-w-xs">
      <IconSearch class="absolute top-2.5 left-2.5 size-4 text-muted-foreground" />
      <Input bind:value={query} placeholder="Search projects" class="pl-8" aria-label="Search projects" />
    </div>
  </div>
  {#if projects.error}<p class="text-sm text-destructive">{projects.error}</p>{/if}
  {#if !projects.data && !projects.error}
    <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">{#each [0, 1, 2] as i (i)}<Skeleton class="h-44 rounded-xl" />{/each}</div>
  {/if}
  {#if projects.data}
    <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
      {#each shown as project (project.name)}
        {@const live = Boolean(project.revision)}
        <article class="group relative flex flex-col gap-4 rounded-xl border bg-card p-4 transition duration-200 hover:-translate-y-0.5 hover:border-fuchsia-500/50 hover:shadow-xl hover:shadow-fuchsia-500/10">
          <div class="flex items-start gap-3">
            <div class="flex size-11 shrink-0 items-center justify-center rounded-lg bg-gradient-to-br from-violet-600 via-fuchsia-600 to-orange-500 text-lg font-black text-white uppercase shadow-md">{project.name[0]}</div>
            <div class="min-w-0 flex-1">
              <h3 class="truncate leading-tight font-semibold">
                <a href={projectHref(project.name)} class="after:absolute after:inset-0 after:content-['']">{project.name}</a>
              </h3>
              <p class="truncate text-xs text-muted-foreground">
                {#if live}deployed {ago(project.deployed_at)} · <span class="font-mono">{project.revision?.slice(0, 8)}</span>{:else}Not deployed yet{/if}
              </p>
            </div>
            <Badge variant={live ? "outline" : "secondary"} class="gap-1">
              <span class="size-1.5 rounded-full {live ? 'bg-emerald-500' : 'bg-muted-foreground'}"></span>{live ? "Live" : "Draft"}
            </Badge>
          </div>
          <div class="flex min-h-14 flex-wrap content-start gap-1.5">
            {#if project.modules > 0}<Chip>{#snippet icon()}<IconCode />{/snippet}{plural(project.modules, "module")}</Chip>{/if}
            {#if project.assets > 0}<Chip>{#snippet icon()}<IconWorld />{/snippet}{plural(project.assets, "asset")}</Chip>{/if}
            {#if project.kv > 0}<Chip>{#snippet icon()}<IconKey />{/snippet}{project.kv} KV</Chip>{/if}
            {#if project.tables > 0}<Chip>{#snippet icon()}<IconTable />{/snippet}{plural(project.tables, "table")}</Chip>{/if}
            {#if project.queues.length > 0}<Chip>{#snippet icon()}<IconStack2 />{/snippet}{project.queues.join(", ")}</Chip>{/if}
            {#if project.crons.length > 0}<Chip>{#snippet icon()}<IconClock />{/snippet}{project.crons.length} cron</Chip>{/if}
            {#if project.vars + project.secrets > 0}<Chip>{#snippet icon()}<IconLock />{/snippet}{project.vars} vars · {project.secrets} secrets</Chip>{/if}
            {#if project.revisions > 1}<Chip>{#snippet icon()}<IconHistory />{/snippet}{plural(project.revisions, "revision")}</Chip>{/if}
          </div>
          <div class="relative z-10 flex items-center gap-1 border-t pt-3 text-xs">
            <Button size="sm" variant="ghost" class="h-7 px-2" href={projectHref(project.name, "code")}><IconCode /> Code</Button>
            <Button size="sm" variant="ghost" class="h-7 px-2" href={projectHref(project.name, "kv")}><IconKey /> Data</Button>
            <Button size="sm" variant="ghost" class="h-7 px-2" href={projectHref(project.name, "logs")}><IconTerminal2 /> Logs</Button>
            <Button size="sm" variant="ghost" class="ml-auto h-7 px-2 text-fuchsia-600 dark:text-fuchsia-400" href={`/apps/${project.name}/`} target="_blank">
              <IconPlayerPlay /> Open
            </Button>
          </div>
        </article>
      {/each}
      {#if !query}
        <form onsubmit={create} class="flex flex-col justify-center gap-3 rounded-xl border-2 border-dashed p-4 text-sm transition hover:border-fuchsia-500/50">
          <div class="flex items-center gap-2 font-medium"><IconPlus class="size-4" /> New project</div>
          <Input bind:value={name} oninput={() => (name = name.toLowerCase())} placeholder="my-project" aria-label="Project name" />
          <div class="flex flex-wrap gap-1.5" role="radiogroup" aria-label="Template">
            {#each templates.data?.templates ?? ["hello"] as t (t)}
              <button type="button" role="radio" aria-checked={template === t} onclick={() => (template = t)}
                class="rounded-md border px-2 py-1 text-xs transition {template === t ? 'border-fuchsia-500 bg-fuchsia-500/10 text-foreground' : 'text-muted-foreground hover:bg-muted'}">{t}</button>
            {/each}
          </div>
          <Button type="submit" size="sm" disabled={!name || creating}>{creating ? "Creating…" : "Create and open code"}</Button>
          {#if failure}<p class="text-xs text-destructive">{failure}</p>{/if}
          <p class="text-xs text-muted-foreground">Or from a terminal: <code>neocloud init {name || "my-project"} -t {template} && neocloud dev {name || "my-project"}</code></p>
        </form>
      {/if}
      {#if query && shown.length === 0}
        <p class="col-span-full py-8 text-center text-sm text-muted-foreground">No projects match “{query}”.</p>
      {/if}
    </div>
  {/if}
</div>
