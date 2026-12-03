<script lang="ts">
  import AppAvatar from "../atoms/AppAvatar.svelte";

  /** The sidebar's card for the open project: its avatar, name and live revision. */
  let { name, revision, testid = "sidebar-project" }: { name: string; revision?: string | null; testid?: string } = $props();
</script>

<div data-testid={testid} class="flex items-center gap-2 rounded-lg border bg-sidebar-accent/40 px-3 py-2">
  <AppAvatar {name} testid="{testid}-avatar" />
  <div class="min-w-0">
    <div data-testid="{testid}-name" class="truncate text-sm font-semibold">{name}</div>
    <div data-testid="{testid}-revision" class="truncate font-mono text-[11px] text-muted-foreground">{revision ?? "not deployed"}</div>
  </div>
</div>
