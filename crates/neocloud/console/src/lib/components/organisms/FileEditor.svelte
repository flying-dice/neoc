<script lang="ts">
  import { IconDeviceFloppy } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import Empty from "../atoms/Empty.svelte";
  import Surface from "../atoms/Surface.svelte";

  /** One file's text in a plain editor. Tab inserts a tab; ⌘S / Ctrl-S asks to deploy. */
  let { selected, content, isEntry, dirty, onedit, ondeploy }: {
    /** The open file's name; undefined when none is picked. */
    selected?: string;
    content?: string;
    isEntry: boolean;
    dirty: boolean;
    onedit: (text: string) => void;
    ondeploy: () => void;
  } = $props();

  function keydown(event: KeyboardEvent) {
    const target = event.currentTarget as HTMLTextAreaElement;
    if (event.key === "Tab") {
      event.preventDefault();
      const { selectionStart: s, selectionEnd: e, value } = target;
      target.value = value.slice(0, s) + "\t" + value.slice(e);
      target.selectionStart = target.selectionEnd = s + 1;
      onedit(target.value);
    }
    if ((event.metaKey || event.ctrlKey) && event.key === "s") {
      event.preventDefault();
      ondeploy();
    }
  }
</script>

<Surface testid="file-editor" class="flex flex-col">
  {#if selected && content !== undefined}
    <div class="flex items-center gap-2 border-b px-3 py-2 text-xs text-muted-foreground">
      <span data-testid="file-editor-name" class="font-mono">{selected}</span>
      {#if isEntry}<Badge data-testid="file-editor-entry" variant="outline" class="text-[10px]">entry</Badge>{/if}
      <span class="ml-auto">{content.split("\n").length} lines</span>
      {#if dirty}<IconDeviceFloppy data-testid="file-editor-dirty" class="size-3.5" />{/if}
    </div>
    <textarea
      data-testid="file-editor-text"
      class="min-h-[28rem] flex-1 resize-none bg-transparent p-3 font-mono text-[13px] leading-relaxed whitespace-pre outline-none [tab-size:2]"
      wrap="off" spellcheck="false" value={content} oninput={(e) => onedit(e.currentTarget.value)} onkeydown={keydown}
      aria-label="Contents of {selected}"></textarea>
  {:else}
    <Empty testid="file-editor-empty">Pick a file.</Empty>
  {/if}
</Surface>
