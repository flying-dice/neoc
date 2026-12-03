<script lang="ts">
  import { Badge } from "$lib/components/ui/badge";
  import { projectHref } from "$lib/links";
  import type { BindingEntry } from "$lib/types";

  /** A binding: its local name, the kind of resource, and where it points (another app's owner links to it). */
  let { binding, app, testid = "binding-row" }: { binding: BindingEntry; app: string; testid?: string } = $props();
</script>

<div data-testid={testid} class="flex flex-wrap items-center gap-2">
  <code class="font-semibold">{binding.name}</code><span class="text-muted-foreground">→</span>
  <Badge variant="secondary">{binding.kind}</Badge>
  {#if binding.owner && binding.owner !== app}<a data-testid="{testid}-owner" class="font-mono underline" href={projectHref(binding.owner)}>{binding.owner}</a><span class="text-muted-foreground">/</span>{/if}<code>{binding.resource}</code>
</div>
