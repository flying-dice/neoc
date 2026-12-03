<script lang="ts">
  /** The gradient tile with a project's first letter. */
  let { name, size = "sm", testid = "app-avatar" }: { name: string; size?: "sm" | "lg"; testid?: string } = $props();
</script>

{#if size === "lg"}
  <div data-testid={testid} class="flex size-11 shrink-0 items-center justify-center rounded-lg bg-gradient-to-br from-violet-600 via-fuchsia-600 to-orange-500 text-lg font-black text-white uppercase shadow-md">{name[0]}</div>
{:else}
  <div data-testid={testid} class="flex size-8 shrink-0 items-center justify-center rounded-md bg-gradient-to-br from-violet-600 to-fuchsia-600 text-sm font-bold uppercase text-white">{name[0]}</div>
{/if}
