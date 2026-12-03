<script lang="ts">
  import { IconTrash } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";

  /** A secret's name (its value is never shown) and a delete button. */
  let { name, disabled = false, ondelete, testid = "secret-row" }: { name: string; disabled?: boolean; ondelete: () => void; testid?: string } = $props();
</script>

<li data-testid={testid} class="flex items-center gap-2 rounded-md px-2 py-1 hover:bg-muted">
  <Badge variant="secondary">secret</Badge><code class="text-sm">{name}</code>
  <Button data-testid="{testid}-delete" size="icon" variant="ghost" class="ml-auto size-7" aria-label="Delete {name}" {disabled} onclick={ondelete}><IconTrash /></Button>
</li>
