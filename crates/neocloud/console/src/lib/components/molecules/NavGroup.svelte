<script lang="ts" module>
  import type { Component } from "svelte";
  /** `id` is the stable part of the item's test id (`<group>-<id>`): never the label. */
  export type NavItem = { id: string; href: string; icon: Component; label: string; active: boolean };
</script>

<script lang="ts">
  import * as Sidebar from "$lib/components/ui/sidebar";

  /** A labelled group of sidebar links; the current one is marked active. */
  let { label, items, testid = "nav-group" }: { label: string; items: NavItem[]; testid?: string } = $props();
</script>

<Sidebar.Group data-testid={testid}>
  <Sidebar.GroupLabel>{label}</Sidebar.GroupLabel>
  <Sidebar.GroupContent>
    <Sidebar.Menu>
      {#each items as item (item.href)}
        <Sidebar.MenuItem>
          <Sidebar.MenuButton isActive={item.active} tooltipContent={item.label}>
            {#snippet child({ props })}<a data-testid="{testid}-{item.id}" data-active={item.active} href={item.href} {...props}><item.icon />{item.label}</a>{/snippet}
          </Sidebar.MenuButton>
        </Sidebar.MenuItem>
      {/each}
    </Sidebar.Menu>
  </Sidebar.GroupContent>
</Sidebar.Group>
