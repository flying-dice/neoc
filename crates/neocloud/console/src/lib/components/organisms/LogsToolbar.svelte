<script lang="ts">
  import { IconPlayerPause, IconPlayerPlay, IconTrash } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import * as ToggleGroup from "$lib/components/ui/toggle-group";

  /** The logs page's header controls: level filter, pause/resume, clear. */
  let { level, paused, onlevel, ontogglepause, onclear }: {
    level: string;
    paused: boolean;
    onlevel: (level: string) => void;
    ontogglepause: () => void;
    onclear: () => void;
  } = $props();
</script>

<ToggleGroup.Root data-testid="logs-level" type="single" variant="outline" size="sm" value={level} onValueChange={(v) => v && onlevel(v)}>
  {#each ["all", "error", "warn", "info"] as l (l)}<ToggleGroup.Item data-testid="logs-level-{l}" value={l}>{l}</ToggleGroup.Item>{/each}
</ToggleGroup.Root>
<Button data-testid="logs-pause" data-paused={paused} size="sm" variant="outline" onclick={ontogglepause}>{#if paused}<IconPlayerPlay /> Resume{:else}<IconPlayerPause /> Pause{/if}</Button>
<Button data-testid="logs-clear" size="sm" variant="ghost" onclick={onclear}><IconTrash /> Clear</Button>
