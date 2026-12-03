<script lang="ts">
  import * as Dialog from "$lib/components/ui/dialog";
  import SearchInput from "../molecules/SearchInput.svelte";
  import { cn } from "$lib/utils";
  import { slug } from "$lib/testid";
  import type { ModuleGroup } from "$lib/types";
  import { filterGroups, flatModules } from "./moduleSearch";

  /** Search the modules the app does not have yet and add one: arrows move, Enter adds and closes, Escape closes. */
  let { open = $bindable(false), groups, onadd, query = "" }: {
    open?: boolean;
    /** The modules not yet listed, by kind. */
    groups: ModuleGroup[];
    onadd: (module: string) => void;
    /** The text the search starts with. */
    query?: string;
  } = $props();

  let text = $state("");
  let cursor = $state(0);
  const shown = $derived(filterGroups(groups, text));
  const flat = $derived(flatModules(shown));
  const active = $derived(Math.min(cursor, Math.max(flat.length - 1, 0)));

  $effect(() => { if (open) { text = query; cursor = 0; } });
  $effect(() => { void text; cursor = 0; });
  $effect(() => { document.getElementById(`add-module-${active}`)?.scrollIntoView({ block: "nearest" }); });

  function add(module: string) {
    onadd(module);
    open = false;
  }
  function keydown(event: KeyboardEvent) {
    if (event.key === "ArrowDown") { cursor = Math.min(active + 1, flat.length - 1); event.preventDefault(); }
    else if (event.key === "ArrowUp") { cursor = Math.max(active - 1, 0); event.preventDefault(); }
    else if (event.key === "Enter" && flat[active]) { add(flat[active].module); event.preventDefault(); }
  }
  const indexOf = (module: string) => flat.findIndex((m) => m.module === module);
</script>

<Dialog.Root bind:open>
  <Dialog.Content data-testid="add-module-dialog" class="sm:max-w-lg">
    <Dialog.Header>
      <Dialog.Title data-testid="add-module-dialog-title">Add module</Dialog.Title>
      <Dialog.Description>Search the modules this app may be granted.</Dialog.Description>
    </Dialog.Header>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="grid gap-3" onkeydown={keydown}>
      <SearchInput testid="add-module-dialog-search" bind:value={text} placeholder="Search by name or what it does" ariaLabel="Search modules" />
      <div data-testid="add-module-dialog-list" class="max-h-80 space-y-4 overflow-y-auto" role="listbox" aria-label="Modules">
        {#each shown as group (group.kind)}
          <section data-testid="add-module-dialog-group-{group.kind}" class="space-y-1">
            <h3 class="px-2 text-xs font-medium tracking-wide text-muted-foreground uppercase">{group.title}</h3>
            {#each group.modules as module (module.module)}
              {@const i = indexOf(module.module)}
              <button type="button" id="add-module-{i}" data-testid="add-module-dialog-option-{slug(module.module)}" data-active={i === active} role="option" aria-selected={i === active} tabindex="-1"
                class={cn("block w-full rounded-md px-2 py-1.5 text-left", i === active ? "bg-accent text-accent-foreground" : "hover:bg-accent/50")}
                onmousemove={() => (cursor = i)} onclick={() => add(module.module)}>
                <code class="text-xs font-semibold">{module.module}</code>
                <span class="block text-xs text-muted-foreground">{module.summary}</span>
              </button>
            {/each}
          </section>
        {:else}
          <p data-testid="add-module-dialog-empty" class="px-2 py-6 text-center text-sm text-muted-foreground">
            {groups.length === 0 ? "Every offered module is already listed." : `No modules match "${text}".`}
          </p>
        {/each}
      </div>
    </div>
  </Dialog.Content>
</Dialog.Root>
