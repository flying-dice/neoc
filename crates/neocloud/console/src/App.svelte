<script lang="ts">
  import Shell from "$lib/pages/Shell.svelte";
  import Projects from "$lib/pages/Projects.svelte";
  import Cluster from "$lib/pages/Cluster.svelte";
  import Adapters from "$lib/pages/Adapters.svelte";
  import Overview from "$lib/pages/project/Overview.svelte";
  import Code from "$lib/pages/project/Code.svelte";
  import Deployments from "$lib/pages/project/Deployments.svelte";
  import Releases from "$lib/pages/project/Releases.svelte";
  import Environment from "$lib/pages/project/Environment.svelte";
  import Kv from "$lib/pages/project/Kv.svelte";
  import Sql from "$lib/pages/project/Sql.svelte";
  import Queues from "$lib/pages/project/Queues.svelte";
  import Logs from "$lib/pages/project/Logs.svelte";
  import { router } from "$lib/data/route.svelte";
  import type { Section } from "$lib/links";
  import type { Component } from "svelte";

  const route = $derived(router.route);
  const pages = { overview: Overview, code: Code, deployments: Deployments, releases: Releases, environment: Environment, kv: Kv, sql: Sql, queues: Queues, logs: Logs } satisfies Record<Section, Component<{ app: string }>>;
</script>

<Shell>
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
</Shell>
