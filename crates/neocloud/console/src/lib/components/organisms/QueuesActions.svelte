<script lang="ts">
  import { Badge } from "$lib/components/ui/badge";

  /** The queues page's header: which adapter carries the queues (once known). */
  let { adapter }: { adapter?: string } = $props();
</script>

{#if adapter}<Badge data-testid="queues-adapter" variant="outline">adapter: {adapter}</Badge>{/if}
