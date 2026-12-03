<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import StatusBadge from "./StatusBadge.svelte";

  /** A badge led by a status dot. */
  const { Story } = defineMeta({ title: "Molecules/StatusBadge", component: StatusBadge });
</script>

<Story name="States">
  {#snippet template()}
    <div class="flex flex-wrap gap-2">
      <StatusBadge tone="ok">Live</StatusBadge>
      <StatusBadge tone="idle" variant="secondary">Draft</StatusBadge>
      <StatusBadge tone="onDanger" variant="destructive">missing</StatusBadge>
      <StatusBadge tone="info">preview</StatusBadge>
      <StatusBadge tone="warn">available</StatusBadge>
      <StatusBadge tone="busy">building…</StatusBadge>
      <StatusBadge tone="error">failed</StatusBadge>
    </div>
  {/snippet}
</Story>
