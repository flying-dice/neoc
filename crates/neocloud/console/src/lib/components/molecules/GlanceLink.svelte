<script lang="ts">
  import type { Component, Snippet } from "svelte";

  /** One line of the project summary: an icon and a count. A link when it has an `href`. */
  let { icon: Icon, href, children }: { icon: Component<{ class?: string }>; href?: string; children: Snippet } = $props();
</script>

{#if href}
  <a class="flex items-center gap-2 rounded-md px-2 py-1 hover:bg-muted" {href}><Icon class="size-4" />{@render children()}</a>
{:else}
  <div class="flex items-center gap-2 px-2 py-1"><Icon class="size-4" />{@render children()}</div>
{/if}
