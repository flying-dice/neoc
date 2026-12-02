<script lang="ts">
  import { IconClock, IconCode, IconExternalLink, IconKey, IconLock, IconPlayerPlay, IconStack2, IconTable, IconWorld } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import * as Card from "$lib/components/ui/card";
  import { Input } from "$lib/components/ui/input";
  import { Skeleton } from "$lib/components/ui/skeleton";
  import { Textarea } from "$lib/components/ui/textarea";
  import Page from "$lib/components/app/Page.svelte";
  import Failure from "$lib/components/app/Failure.svelte";
  import { activeApp } from "$lib/active.svelte";
  import { api, message } from "$lib/api";
  import { time } from "$lib/format";
  import { poll } from "$lib/poll.svelte";
  import { projectHref } from "$lib/route.svelte";
  import type { Project } from "$lib/types";

  let { app }: { app: string } = $props();
  const live = activeApp(() => app);
  const projects = poll<{ projects: Project[] }>(() => "/api/projects", 5000);
  const project = $derived(projects.data?.projects.find((p) => p.name === app));
  const files = $derived(Object.keys(live.bundle?.files ?? {}));
  const modules = $derived(files.filter((f) => f.endsWith(".luau")));
  const assets = $derived(files.filter((f) => f.startsWith("public/")));

  let method = $state("GET");
  let path = $state("/");
  let body = $state("");
  let result = $state<{ status: number; node: string; headers: Record<string, string>; body: string; ms: number }>();
  let failure = $state<string>();
  async function invoke(event: SubmitEvent) {
    event.preventDefault();
    failure = undefined;
    const started = performance.now();
    try {
      const r = await api<{ status: number; node: string; headers: Record<string, string>; body: string }>(`/api/apps/${app}/invoke`, {
        method: "POST", json: { method, path, body: body || undefined, headers: body ? { "content-type": "application/json" } : {} },
      });
      result = { ...r, ms: Math.round(performance.now() - started) };
    } catch (e) {
      failure = message(e);
    }
  }
  const pretty = (text: string) => { try { return JSON.stringify(JSON.parse(text), null, 2); } catch { return text; } };
</script>

<Page title={app}>
  {#snippet description()}
    {#if live.active}
      Live as <span class="font-mono">{live.active.id}</span> ({live.active.label}), deployed {time(live.active.created_at)}.
    {:else if !live.loading}
      Not deployed yet. Deploy it with <code>neocloud deploy</code> or open the code editor.
    {/if}
  {/snippet}
  {#snippet actions()}
    <Button variant="outline" href={projectHref(app, "code")}><IconCode /> Code</Button>
    <Button href={`/apps/${app}/`} target="_blank"><IconExternalLink /> Open app</Button>
  {/snippet}
  <Failure error={live.error} />
  {#if !live.bundle && live.loading}<Skeleton class="h-48" />{/if}
  <div class="grid gap-4 xl:grid-cols-3">
    <Card.Root class="xl:col-span-2">
      <Card.Header><Card.Title class="text-base">Try it</Card.Title><Card.Description>Send a request to the live revision on the node serving the console.</Card.Description></Card.Header>
      <Card.Content class="space-y-3">
        <form onsubmit={invoke} class="flex flex-wrap gap-2">
          <select bind:value={method} class="h-9 rounded-md border bg-background px-2 text-sm" aria-label="Method">
            {#each ["GET", "POST", "PUT", "PATCH", "DELETE"] as m (m)}<option>{m}</option>{/each}
          </select>
          <Input bind:value={path} class="min-w-48 flex-1 font-mono" aria-label="Path" />
          <Button type="submit"><IconPlayerPlay /> Send</Button>
        </form>
        {#if method !== "GET" && method !== "DELETE"}
          <Textarea bind:value={body} placeholder={'{"text": "a JSON body"}'} class="min-h-20 font-mono text-xs" />
        {/if}
        <Failure error={failure} />
        {#if result}
          <div class="flex flex-wrap items-center gap-2 text-xs">
            <Badge variant={result.status < 400 ? "outline" : "destructive"}>{result.status}</Badge>
            <span class="text-muted-foreground">{result.ms} ms · {result.node} · {result.headers["content-type"] ?? ""}</span>
          </div>
          <pre class="max-h-96 overflow-auto rounded-md border bg-muted/40 p-3 font-mono text-xs whitespace-pre-wrap">{pretty(result.body)}</pre>
        {/if}
      </Card.Content>
    </Card.Root>
    <Card.Root>
      <Card.Header><Card.Title class="text-base">At a glance</Card.Title></Card.Header>
      <Card.Content class="space-y-2 text-sm">
        <a class="flex items-center gap-2 rounded-md px-2 py-1 hover:bg-muted" href={projectHref(app, "code")}><IconCode class="size-4" />{modules.length} Luau modules</a>
        <a class="flex items-center gap-2 rounded-md px-2 py-1 hover:bg-muted" href={projectHref(app, "code")}><IconWorld class="size-4" />{assets.length} static files</a>
        <a class="flex items-center gap-2 rounded-md px-2 py-1 hover:bg-muted" href={projectHref(app, "kv")}><IconKey class="size-4" />{project?.kv ?? 0} keys</a>
        <a class="flex items-center gap-2 rounded-md px-2 py-1 hover:bg-muted" href={projectHref(app, "sql")}><IconTable class="size-4" />{project?.tables ?? 0} SQL tables</a>
        <a class="flex items-center gap-2 rounded-md px-2 py-1 hover:bg-muted" href={projectHref(app, "environment")}><IconLock class="size-4" />{Object.keys(live.bundle?.vars ?? {}).length} variables · {project?.secrets ?? 0} secrets</a>
        <a class="flex items-center gap-2 rounded-md px-2 py-1 hover:bg-muted" href={projectHref(app, "queues")}><IconStack2 class="size-4" />{Object.keys(live.bundle?.queues ?? {}).join(", ") || "no queues"}</a>
        <div class="flex items-center gap-2 px-2 py-1"><IconClock class="size-4" />{live.bundle?.crons.join(" · ") || "no cron triggers"}</div>
      </Card.Content>
    </Card.Root>
  </div>
  <Card.Root>
    <Card.Header><Card.Title class="text-base">Endpoints</Card.Title></Card.Header>
    <Card.Content class="grid gap-1 font-mono text-xs">
      <span>{location.origin}/apps/{app}/</span>
      <span class="text-muted-foreground">http://{app}.&lt;app-domain&gt;/ · previews at /apps/{app}@&lt;revision&gt;/</span>
    </Card.Content>
  </Card.Root>
</Page>
