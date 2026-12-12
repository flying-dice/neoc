<script lang="ts">
  import * as Card from "$lib/components/ui/card";
  import { appUrl } from "$lib/links";

  /** Where the app answers: its path on this node, its host name, its previews. */
  let { app, origin }: { app: string; origin: string } = $props();
</script>

<Card.Root data-testid="endpoints-card">
  <Card.Header><Card.Title class="text-base">Endpoints</Card.Title></Card.Header>
  <Card.Content class="grid gap-1 font-mono text-xs">
    <span data-testid="endpoints-path">{appUrl(app).startsWith("/") ? origin : ""}{appUrl(app)}</span>
    <span class="text-muted-foreground">http://{app}.&lt;app-domain&gt;/ · previews at {appUrl(app, "<revision>")}</span>
  </Card.Content>
</Card.Root>
