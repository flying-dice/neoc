<script lang="ts">
  import { IconFilePlus } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import Surface from "../atoms/Surface.svelte";
  import FileRow from "../molecules/FileRow.svelte";

  /** The app's files, a mark on the ones that changed, and a field to add a new one. */
  let { names, selected, entry, changed, onselect, onremove, onadd }: {
    names: string[];
    selected?: string;
    /** The entry module: it cannot be deleted. */
    entry: string;
    /** Names of the files that differ from the live revision. */
    changed: string[];
    onselect: (name: string) => void;
    onremove: (name: string) => void;
    /** Returns true when the name was accepted, so the field can be cleared. */
    onadd: (name: string) => boolean;
  } = $props();

  let adding = $state("");
  function add(event: SubmitEvent) {
    event.preventDefault();
    if (onadd(adding)) adding = "";
  }
</script>

<Surface class="flex flex-col">
  <ul class="flex-1 overflow-auto p-1 text-sm">
    {#each names as name (name)}
      <FileRow {name} selected={selected === name} changed={changed.includes(name)} removable={name !== entry}
        onselect={() => onselect(name)} onremove={() => onremove(name)} />
    {/each}
  </ul>
  <form onsubmit={add} class="flex gap-1 border-t p-2">
    <Input bind:value={adding} placeholder="new.luau or public/x.css" class="h-8 font-mono text-xs" />
    <Button type="submit" size="icon" variant="ghost" class="size-8" aria-label="Add file"><IconFilePlus /></Button>
  </form>
</Surface>
