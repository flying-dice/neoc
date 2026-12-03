<script lang="ts">
  import { Badge } from "$lib/components/ui/badge";
  import type { ResourceEntry } from "$lib/types";

  /** A resource an app owns and who it is shared with. */
  let { entry, testid = "resource-row" }: { entry: ResourceEntry; testid?: string } = $props();
</script>

<div data-testid={testid} class="flex flex-wrap items-center gap-2">
  <Badge variant="secondary">{entry.kind}</Badge><code>{entry.name}</code>
  <span data-testid="{testid}-sharing" class="text-xs text-muted-foreground">{entry.sharing}</span>
</div>
