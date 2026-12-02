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

<ToggleGroup.Root type="single" variant="outline" size="sm" value={level} onValueChange={(v) => v && onlevel(v)}>
  {#each ["all", "error", "warn", "info"] as l (l)}<ToggleGroup.Item value={l}>{l}</ToggleGroup.Item>{/each}
</ToggleGroup.Root>
<Button size="sm" variant="outline" onclick={ontogglepause}>{#if paused}<IconPlayerPlay /> Resume{:else}<IconPlayerPause /> Pause{/if}</Button>
<Button size="sm" variant="ghost" onclick={onclear}><IconTrash /> Clear</Button>
