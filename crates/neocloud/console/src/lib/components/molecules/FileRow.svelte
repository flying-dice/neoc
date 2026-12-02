<script lang="ts">
  import { IconFile, IconTrash, IconWorld } from "@tabler/icons-svelte-runes";

  /** A file in the editor's list: select it, see that it changed, delete it (unless it is the entry). */
  let { name, selected, changed, removable, onselect, onremove }: {
    name: string;
    selected: boolean;
    changed: boolean;
    removable: boolean;
    onselect: () => void;
    onremove: () => void;
  } = $props();
</script>

<li class="group flex items-center">
  <button type="button" onclick={onselect}
    class="flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1.5 text-left {selected ? 'bg-muted font-medium' : 'hover:bg-muted/60'}">
    {#if name.startsWith("public/")}<IconWorld class="size-4 shrink-0 text-muted-foreground" />{:else}<IconFile class="size-4 shrink-0 text-muted-foreground" />{/if}
    <span class="truncate font-mono text-xs">{name}</span>
    {#if changed}<span class="ml-auto size-1.5 shrink-0 rounded-full bg-primary" title="changed"></span>{/if}
  </button>
  {#if removable}
    <button type="button" class="invisible p-1 text-muted-foreground group-hover:visible hover:text-destructive" aria-label="Delete {name}" onclick={onremove}><IconTrash class="size-3.5" /></button>
  {/if}
</li>
