<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import SiteHeader from "./SiteHeader.svelte";
  import * as Sidebar from "$lib/components/ui/sidebar";

  /** The bar over every page: breadcrumb, cluster health, and the tools at the end. */
  const { Story } = defineMeta({
    title: "Organisms/SiteHeader",
    component: SiteHeader,
    parameters: { layout: "fullscreen" },
    args: { status: "2/3 nodes ready", healthy: 2, unreachable: false },
    render: framed,
  });
  type Args = Parameters<typeof SiteHeader>[1];
</script>

{#snippet framed(args: Args)}
  <Sidebar.Provider><div class="w-full"><SiteHeader {...args} /></div></Sidebar.Provider>
{/snippet}

<Story name="Projects" args={{ route: { page: "projects" } }} />
<Story name="Cluster" args={{ route: { page: "cluster" } }} />
<Story name="Project overview" args={{ route: { page: "project", app: "notes", section: "overview" } }} />
<Story name="Project section" args={{ route: { page: "project", app: "notes", section: "deployments" } }} />
<Story name="Connecting" args={{ route: { page: "projects" }, status: "Connecting…", healthy: 0 }} />
<Story name="Unreachable" args={{ route: { page: "projects" }, status: "Unreachable", healthy: 0, unreachable: true }} />
