<script lang="ts" module>
  import type { Component } from "svelte";
  export type NavItem = { href: string; icon: Component; label: string; active: boolean };
</script>

<script lang="ts">
  import * as Sidebar from "$lib/components/ui/sidebar";

  /** A labelled group of sidebar links; the current one is marked active. */
  let { label, items }: { label: string; items: NavItem[] } = $props();
</script>

<Sidebar.Group>
  <Sidebar.GroupLabel>{label}</Sidebar.GroupLabel>
  <Sidebar.GroupContent>
    <Sidebar.Menu>
      {#each items as item (item.href)}
        <Sidebar.MenuItem>
          <Sidebar.MenuButton isActive={item.active} tooltipContent={item.label}>
            {#snippet child({ props })}<a href={item.href} {...props}><item.icon />{item.label}</a>{/snippet}
          </Sidebar.MenuButton>
        </Sidebar.MenuItem>
      {/each}
    </Sidebar.Menu>
  </Sidebar.GroupContent>
</Sidebar.Group>
