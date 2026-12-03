<script lang="ts">
  import { IconCheck, IconCopy } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";

  /** A line of code with a button that copies the whole text; `display` is what is shown when it differs (a masked secret). */
  let { text, display = text, label, testid = "copy-field" }: { text: string; display?: string; label: string; testid?: string } = $props();
  let copied = $state(false);
  let unavailable = $state(false);
  /** The clipboard needs a secure page (HTTPS or localhost): on plain HTTP the button says so instead of failing silently. */
  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      unavailable = true;
      setTimeout(() => (unavailable = false), 3000);
    }
  }
</script>

<div data-testid={testid} class="flex items-center gap-2">
  <code data-testid="{testid}-text" class="min-w-0 flex-1 truncate rounded bg-muted px-2 py-1 text-xs">{display}</code>
  {#if unavailable}<span data-testid="{testid}-unavailable" class="text-xs text-muted-foreground" role="status">Copy needs HTTPS: select the text instead.</span>{/if}
  <Button data-testid="{testid}-button" size="icon" variant="ghost" class="size-7" aria-label={label} onclick={copy}>
    {#if copied}<IconCheck />{:else}<IconCopy />{/if}
  </Button>
</div>
