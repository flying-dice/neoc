<script lang="ts">
  import type { Snippet } from "svelte";
  import * as Breadcrumb from "$lib/components/ui/breadcrumb";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import { Separator } from "$lib/components/ui/separator";
  import * as Sidebar from "$lib/components/ui/sidebar";
  import StatusDot from "../atoms/StatusDot.svelte";
  import { type Route, clusterHref, consolePages, projectHref, projectsHref, sectionTitle } from "$lib/links";

  /** The bar over every page: sidebar toggle, breadcrumb, the cluster's health, and the `tools` (dialogs) at the end. */
  let { route, status, healthy, unreachable, tools }: {
    route: Route;
    /** The cluster in words: "2/3 nodes ready", "Connecting…", "Unreachable". */
    status: string;
    /** How many nodes are healthy. */
    healthy: number;
    unreachable: boolean;
    tools?: Snippet;
  } = $props();

  const pageTitle = $derived(consolePages.find((p) => p.page === route.page)?.title);
</script>

<header data-testid="site-header" class="flex h-(--header-height) shrink-0 items-center gap-2 border-b">
  <div class="flex w-full items-center gap-1 px-4 lg:gap-2 lg:px-6">
    <Sidebar.Trigger data-testid="site-header-sidebar-toggle" class="-ml-1" />
    <Separator orientation="vertical" class="mx-2 data-[orientation=vertical]:h-4" />
    <Breadcrumb.Root data-testid="site-header-breadcrumb">
      <Breadcrumb.List>
        <Breadcrumb.Item>
          {#if route.page === "projects"}<Breadcrumb.Page data-testid="breadcrumb-projects">Projects</Breadcrumb.Page>{:else}<Breadcrumb.Link data-testid="breadcrumb-projects" href={projectsHref}>Projects</Breadcrumb.Link>{/if}
        </Breadcrumb.Item>
        {#if pageTitle}
          <Breadcrumb.Separator />
          <Breadcrumb.Item><Breadcrumb.Page data-testid="breadcrumb-page">{pageTitle}</Breadcrumb.Page></Breadcrumb.Item>
        {/if}
        {#if route.page === "project"}
          <Breadcrumb.Separator />
          <Breadcrumb.Item>
            {#if route.section === "overview"}<Breadcrumb.Page data-testid="breadcrumb-app">{route.app}</Breadcrumb.Page>{:else}<Breadcrumb.Link data-testid="breadcrumb-app" href={projectHref(route.app)}>{route.app}</Breadcrumb.Link>{/if}
          </Breadcrumb.Item>
          {#if route.section !== "overview"}
            <Breadcrumb.Separator />
            <Breadcrumb.Item><Breadcrumb.Page data-testid="breadcrumb-section">{sectionTitle[route.section]}</Breadcrumb.Page></Breadcrumb.Item>
          {/if}
        {/if}
      </Breadcrumb.List>
    </Breadcrumb.Root>
    <div class="ml-auto flex items-center gap-2">
      <Badge data-testid="site-header-cluster-status" data-unreachable={unreachable} variant={healthy > 0 ? "outline" : "secondary"} class="gap-1.5">
        <StatusDot testid="site-header-cluster-dot" tone={unreachable ? "danger" : healthy > 0 ? "ok" : "idle"} />
        {status}
      </Badge>
      <Button data-testid="site-header-cluster" variant="ghost" size="sm" class="hidden sm:flex" href={clusterHref}>Cluster</Button>
      {@render tools?.()}
    </div>
  </div>
</header>
