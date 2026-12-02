<script lang="ts">
  import { IconDeviceFloppy, IconFile, IconFilePlus, IconRefresh, IconRocket, IconTrash, IconWorld } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import Page from "$lib/components/app/Page.svelte";
  import Surface from "$lib/components/app/Surface.svelte";
  import Failure from "$lib/components/app/Failure.svelte";
  import Empty from "$lib/components/app/Empty.svelte";
  import { activeApp } from "$lib/active.svelte";
  import { api, message } from "$lib/api";

  let { app }: { app: string } = $props();
  const live = activeApp(() => app);

  /** The working copy: the active bundle's files until the person edits them. */
  let files = $state<Record<string, string>>({});
  let base = $state<string>();
  let selected = $state<string>();
  let dirty = $state(false);
  let label = $state("");
  let failure = $state<string>();
  let notice = $state<string>();
  let busy = $state(false);
  let adding = $state("");

  $effect(() => {
    const bundle = live.bundle;
    const id = live.active?.id;
    if (bundle && id && id !== base && !dirty) {
      files = { ...bundle.files };
      base = id;
      if (!selected || !(selected in files)) selected = bundle.entry in files ? bundle.entry : Object.keys(files)[0];
    }
  });

  const names = $derived(Object.keys(files).sort((a, b) => (a.startsWith("public/") ? 1 : 0) - (b.startsWith("public/") ? 1 : 0) || a.localeCompare(b)));
  const changed = $derived(
    live.bundle ? names.filter((n) => live.bundle!.files[n] !== files[n]).length + Object.keys(live.bundle.files).filter((n) => !(n in files)).length : 0,
  );

  function edit(text: string) {
    if (!selected) return;
    files[selected] = text;
    dirty = true;
  }
  function keydown(event: KeyboardEvent) {
    const target = event.currentTarget as HTMLTextAreaElement;
    if (event.key === "Tab") {
      event.preventDefault();
      const { selectionStart: s, selectionEnd: e, value } = target;
      target.value = value.slice(0, s) + "\t" + value.slice(e);
      target.selectionStart = target.selectionEnd = s + 1;
      edit(target.value);
    }
    if ((event.metaKey || event.ctrlKey) && event.key === "s") {
      event.preventDefault();
      void deploy();
    }
  }
  function add(event: SubmitEvent) {
    event.preventDefault();
    const name = adding.trim().replace(/^\/+/, "");
    if (!name || name in files) return;
    if (!name.endsWith(".luau") && !name.startsWith("public/")) {
      failure = "Files are Luau modules (*.luau) or static files under public/.";
      return;
    }
    files[name] = "";
    selected = name;
    adding = "";
    dirty = true;
  }
  function remove(name: string) {
    delete files[name];
    if (selected === name) selected = names.find((n) => n !== name);
    dirty = true;
  }
  function discard() {
    dirty = false;
    base = undefined;
  }
  async function deploy() {
    const bundle = live.bundle;
    if (!bundle || busy) return;
    busy = true;
    failure = undefined;
    notice = undefined;
    try {
      const result = await api<{ revision: string }>(`/api/apps/${app}/deployments`, {
        method: "POST",
        json: { label: label || "edited in the console", entry: bundle.entry, files, vars: bundle.vars, crons: bundle.crons, queues: bundle.queues },
      });
      notice = `Live on every node as ${result.revision}.`;
      dirty = false;
      label = "";
      await live.reload();
    } catch (e) {
      failure = message(e);
    } finally {
      busy = false;
    }
  }
</script>

<Page title="Code" description="The live revision's files. Edit and deploy to make a new revision; every node swaps to it at once. ⌘S deploys.">
  {#snippet actions()}
    {#if dirty}<Badge variant="secondary">{changed} change{changed === 1 ? "" : "s"}</Badge>{/if}
    <Input bind:value={label} placeholder="revision label" class="h-9 w-48" />
    <Button variant="outline" disabled={!dirty || busy} onclick={discard}><IconRefresh /> Discard</Button>
    <Button disabled={!dirty || busy} onclick={deploy}><IconRocket /> {busy ? "Deploying…" : "Deploy"}</Button>
  {/snippet}
  <Failure error={failure ?? live.error} />
  {#if notice}<p class="rounded-md border border-emerald-500/30 bg-emerald-500/5 px-3 py-2 text-sm text-emerald-700 dark:text-emerald-400">{notice}</p>{/if}
  {#if !live.bundle}
    <Surface><Empty>{live.loading ? "Loading…" : "Not deployed yet: run `neocloud deploy` in the app's directory."}</Empty></Surface>
  {:else}
    <div class="grid min-h-[32rem] flex-1 gap-4 lg:grid-cols-[16rem_1fr]">
      <Surface class="flex flex-col">
        <ul class="flex-1 overflow-auto p-1 text-sm">
          {#each names as name (name)}
            <li class="group flex items-center">
              <button type="button" onclick={() => (selected = name)}
                class="flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1.5 text-left {selected === name ? 'bg-muted font-medium' : 'hover:bg-muted/60'}">
                {#if name.startsWith("public/")}<IconWorld class="size-4 shrink-0 text-muted-foreground" />{:else}<IconFile class="size-4 shrink-0 text-muted-foreground" />{/if}
                <span class="truncate font-mono text-xs">{name}</span>
                {#if live.bundle.files[name] !== files[name]}<span class="ml-auto size-1.5 shrink-0 rounded-full bg-fuchsia-500" title="changed"></span>{/if}
              </button>
              {#if name !== live.bundle.entry}
                <button type="button" class="invisible p-1 text-muted-foreground group-hover:visible hover:text-destructive" aria-label="Delete {name}" onclick={() => remove(name)}><IconTrash class="size-3.5" /></button>
              {/if}
            </li>
          {/each}
        </ul>
        <form onsubmit={add} class="flex gap-1 border-t p-2">
          <Input bind:value={adding} placeholder="new.luau or public/x.css" class="h-8 font-mono text-xs" />
          <Button type="submit" size="icon" variant="ghost" class="size-8" aria-label="Add file"><IconFilePlus /></Button>
        </form>
      </Surface>
      <Surface class="flex flex-col">
        {#if selected && selected in files}
          <div class="flex items-center gap-2 border-b px-3 py-2 text-xs text-muted-foreground">
            <span class="font-mono">{selected}</span>
            {#if selected === live.bundle.entry}<Badge variant="outline" class="text-[10px]">entry</Badge>{/if}
            <span class="ml-auto">{files[selected]!.split("\n").length} lines</span>
            {#if dirty}<IconDeviceFloppy class="size-3.5" />{/if}
          </div>
          <textarea
            class="min-h-[28rem] flex-1 resize-none bg-transparent p-3 font-mono text-[13px] leading-relaxed whitespace-pre outline-none [tab-size:2]"
            wrap="off" spellcheck="false" value={files[selected]} oninput={(e) => edit(e.currentTarget.value)} onkeydown={keydown}
            aria-label="Contents of {selected}"></textarea>
        {:else}
          <Empty>Pick a file.</Empty>
        {/if}
      </Surface>
    </div>
  {/if}
</Page>
