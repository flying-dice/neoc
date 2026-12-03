<script lang="ts">
  import { IconShieldExclamation } from "@tabler/icons-svelte-runes";
  import { Button } from "$lib/components/ui/button";
  import { slug } from "$lib/testid";

  /** The modules an app declares that are not granted: named, with the action that grants them. Nothing is granted unless the person asks. */
  let { pending, busy = false, message = "The app declares modules it has not been granted. Until they are, requiring one fails.", ongrant, testid = "grant-requested-notice" }: {
    pending: string[];
    busy?: boolean;
    message?: string;
    ongrant: () => void;
    testid?: string;
  } = $props();
</script>

<div data-testid={testid} class="flex flex-wrap items-start gap-3 rounded-md border border-amber-500/40 bg-amber-500/10 px-3 py-2.5 text-sm" role="status">
  <IconShieldExclamation class="mt-0.5 size-4 shrink-0 text-amber-700 dark:text-amber-300" />
  <div class="min-w-0 flex-1 space-y-1">
    <p>{message}</p>
    <p class="flex flex-wrap gap-1.5">{#each pending as module (module)}<code data-testid="{testid}-module-{slug(module)}" class="rounded bg-background/60 px-1.5 py-0.5 text-xs">{module}</code>{/each}</p>
  </div>
  <Button data-testid="{testid}-grant" size="sm" disabled={busy} onclick={ongrant}>Grant requested modules</Button>
</div>
