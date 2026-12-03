<script lang="ts">
  import { Badge } from "$lib/components/ui/badge";
  import { ago, time } from "$lib/format";
  import type { GrantEvent } from "$lib/types";

  /** One change to an app's modules: what happened to which module, who or what made it, and when. */
  let { event, testid = "grant-event-row" }: { event: GrantEvent; testid?: string } = $props();
</script>

<li data-testid={testid} class="flex items-center gap-2 py-1 text-xs">
  <span data-testid="{testid}-action" class="w-14 shrink-0 text-muted-foreground">{event.action}</span>
  <code data-testid="{testid}-module" class="min-w-0 flex-1 truncate font-semibold">{event.module}</code>
  <Badge data-testid="{testid}-by" variant="secondary" title="Made by {event.by}">{event.by}</Badge>
  <span data-testid="{testid}-at" class="w-16 shrink-0 text-right text-muted-foreground" title={time(event.at)}>{ago(event.at)}</span>
</li>
