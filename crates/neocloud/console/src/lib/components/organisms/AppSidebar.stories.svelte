<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import AppSidebar from "./AppSidebar.svelte";
  import * as Sidebar from "$lib/components/ui/sidebar";

  /** The console's navigation: the node-wide pages, or the sections of the open project. */
  const { Story } = defineMeta({
    title: "Organisms/AppSidebar",
    component: AppSidebar,
    parameters: { layout: "fullscreen" },
    render: framed,
  });
  type Args = Parameters<typeof AppSidebar>[1];
</script>

{#snippet framed(args: Args)}
  <Sidebar.Provider style="--sidebar-width: calc(var(--spacing) * 68); min-height: 40rem">
    <AppSidebar {...args} />
    <Sidebar.Inset><div class="p-6 text-sm text-muted-foreground">The page goes here.</div></Sidebar.Inset>
  </Sidebar.Provider>
{/snippet}

<Story name="Console pages" args={{ route: { page: "projects" } }} />
<Story name="Cluster page" args={{ route: { page: "cluster" } }} />
<Story name="A project (overview)" args={{ route: { page: "project", app: "notes", section: "overview" }, revision: "9f3a21c7b8d4" }} />
<Story name="A project, a section open" args={{ route: { page: "project", app: "notes", section: "kv" }, revision: "9f3a21c7b8d4" }} />
<Story name="A project not deployed" args={{ route: { page: "project", app: "scratch", section: "code" }, revision: null }} />
