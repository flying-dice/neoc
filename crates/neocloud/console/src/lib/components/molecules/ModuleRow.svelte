<script lang="ts">
  import { IconTrash } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import { cn } from "$lib/utils";
  import type { ModuleView } from "$lib/types";

  /** One listed module: its name and summary, whether the app asks for it, and the control that revokes it (or grants it, while it is only requested). */
  let { module, disabled = false, ongrant, onrevoke, testid = "module-row" }: {
    module: ModuleView;
    disabled?: boolean;
    ongrant: () => void;
    onrevoke: () => void;
    testid?: string;
  } = $props();
  /** Asked for and not granted: the one state that needs the person's attention. */
  const waiting = $derived(module.requested && !module.on);
</script>

<li data-testid={testid} data-waiting={waiting} class={cn("flex items-center gap-3 rounded-md px-2 py-1.5", waiting && "bg-amber-500/10 ring-1 ring-amber-500/30")}>
  <div class="min-w-0 flex-1">
    <div class="flex flex-wrap items-center gap-2">
      <code data-testid="{testid}-name" class="text-xs font-semibold">{module.module}</code>
      {#if module.requested}<Badge data-testid="{testid}-requested" variant="secondary" class={cn(waiting && "bg-amber-500/15 text-amber-800 dark:text-amber-300")}>requested by the app</Badge>{/if}
    </div>
    <p data-testid="{testid}-summary" class="text-xs text-muted-foreground">{module.summary}</p>
  </div>
  {#if waiting}
    <Button data-testid="{testid}-grant" size="sm" {disabled} onclick={ongrant}>Grant</Button>
  {:else}
    <Button data-testid="{testid}-remove" size="icon-sm" variant="ghost" {disabled} aria-label="Remove {module.module}" onclick={onrevoke}><IconTrash /></Button>
  {/if}
</li>
