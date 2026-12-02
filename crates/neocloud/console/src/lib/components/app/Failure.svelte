<script lang="ts">
  let { error }: { error?: string | null } = $props();
</script>

{#if error}<p class="rounded-md border border-destructive/30 bg-destructive/5 px-3 py-2 text-sm text-destructive">{error}</p>{/if}
