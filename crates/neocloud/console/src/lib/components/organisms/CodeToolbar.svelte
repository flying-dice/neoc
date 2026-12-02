<script lang="ts">
  import { IconRefresh, IconRocket } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { plural } from "$lib/format";

  /** The code page's header controls: how many files changed, a revision label, discard and deploy. */
  let { dirty, changed, busy, label = $bindable(""), ondiscard, ondeploy }: {
    dirty: boolean;
    changed: number;
    busy: boolean;
    label?: string;
    ondiscard: () => void;
    ondeploy: () => void;
  } = $props();
</script>

{#if dirty}<Badge variant="secondary">{plural(changed, "change")}</Badge>{/if}
<Input bind:value={label} placeholder="revision label" class="h-9 w-48" />
<Button variant="outline" disabled={!dirty || busy} onclick={ondiscard}><IconRefresh /> Discard</Button>
<Button disabled={!dirty || busy} onclick={ondeploy}><IconRocket /> {busy ? "Deploying…" : "Deploy"}</Button>
