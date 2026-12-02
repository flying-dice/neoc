<script lang="ts">
  import * as Sidebar from "$lib/components/ui/sidebar";
  import AppSidebar from "$lib/components/app/AppSidebar.svelte";
  import SiteHeader from "$lib/components/app/SiteHeader.svelte";
  import Projects from "$lib/pages/Projects.svelte";
  import Cluster from "$lib/pages/Cluster.svelte";
  import Adapters from "$lib/pages/Adapters.svelte";
  import Overview from "$lib/pages/project/Overview.svelte";
  import Code from "$lib/pages/project/Code.svelte";
  import Deployments from "$lib/pages/project/Deployments.svelte";
  import Environment from "$lib/pages/project/Environment.svelte";
  import Kv from "$lib/pages/project/Kv.svelte";
  import Sql from "$lib/pages/project/Sql.svelte";
  import Queues from "$lib/pages/project/Queues.svelte";
  import Logs from "$lib/pages/project/Logs.svelte";
  import { router } from "$lib/route.svelte";

  const route = $derived(router.route);
  const pages = { overview: Overview, code: Code, deployments: Deployments, environment: Environment, kv: Kv, sql: Sql, queues: Queues, logs: Logs };
</script>

<Sidebar.Provider style="--sidebar-width: calc(var(--spacing) * 68); --header-height: calc(var(--spacing) * 12);">
  <AppSidebar />
  <Sidebar.Inset>
    <SiteHeader />
    <div class="@container/main flex flex-1 flex-col">
      {#if route.page === "projects"}
        <Projects />
      {:else if route.page === "cluster"}
        <Cluster />
      {:else if route.page === "adapters"}
        <Adapters />
      {:else}
        {@const PageView = pages[route.section]}
        {#key `${route.app}:${route.section}`}<PageView app={route.app} />{/key}
      {/if}
    </div>
  </Sidebar.Inset>
</Sidebar.Provider>
