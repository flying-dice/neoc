<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { IconCode, IconHistory, IconHome } from "@tabler/icons-svelte-runes";
  import NavGroup from "./NavGroup.svelte";
  import * as Sidebar from "$lib/components/ui/sidebar";

  /** A labelled group of sidebar links; the current one is marked. */
  const { Story } = defineMeta({
    title: "Molecules/NavGroup",
    component: NavGroup,
    args: {
      label: "Build",
      items: [
        { href: "#/p/notes", icon: IconHome, label: "Overview", active: true },
        { href: "#/p/notes/code", icon: IconCode, label: "Code", active: false },
        { href: "#/p/notes/deployments", icon: IconHistory, label: "Deployments", active: false },
      ],
    },
    render: inSidebar,
  });
</script>

{#snippet inSidebar(args: { label: string; items: { href: string; icon: typeof IconHome; label: string; active: boolean }[] })}
  <Sidebar.Provider class="min-h-0 w-64 flex-col"><div class="w-64 rounded-lg border bg-sidebar p-2" data-sidebar="sidebar"><NavGroup {...args} /></div></Sidebar.Provider>
{/snippet}

<Story name="With an active item" />
<Story name="Nothing active" args={{ items: [{ href: "#/cluster", icon: IconHome, label: "Cluster", active: false }], label: "Platform" }} />
