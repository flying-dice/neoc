<script lang="ts">
  import AppAvatar from "../atoms/AppAvatar.svelte";

  /** The sidebar's card for the open project: its avatar, name and live revision. */
  let { name, revision }: { name: string; revision?: string | null } = $props();
</script>

<div class="flex items-center gap-2 rounded-lg border bg-sidebar-accent/40 px-3 py-2">
  <AppAvatar {name} />
  <div class="min-w-0">
    <div class="truncate text-sm font-semibold">{name}</div>
    <div class="truncate font-mono text-[11px] text-muted-foreground">{revision ?? "not deployed"}</div>
  </div>
</div>
