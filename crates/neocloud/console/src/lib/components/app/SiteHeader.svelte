<script lang="ts">
  import * as Breadcrumb from "$lib/components/ui/breadcrumb";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import { Separator } from "$lib/components/ui/separator";
  import * as Sidebar from "$lib/components/ui/sidebar";
  import SettingsDialog from "./SettingsDialog.svelte";
  import TokenDialog from "./TokenDialog.svelte";
  import { poll } from "$lib/poll.svelte";
  import { projectHref, projectsHref, router, sectionTitle } from "$lib/route.svelte";
  import type { Cluster } from "$lib/types";

  const route = $derived(router.route);
  const cluster = poll<Cluster>(() => "/api/cluster", 5000);
  const healthy = $derived(cluster.data?.nodes.filter((n) => n.healthy).length ?? 0);
  const total = $derived(cluster.data?.nodes.length ?? 0);
  const status = $derived(
    cluster.error ? "Unreachable" : !cluster.data ? "Connecting…" : `${healthy}/${total} node${total === 1 ? "" : "s"} ready`,
  );
  const pageTitle = $derived(route.page === "cluster" ? "Cluster" : route.page === "adapters" ? "Adapters" : null);
</script>

<header class="flex h-(--header-height) shrink-0 items-center gap-2 border-b">
  <div class="flex w-full items-center gap-1 px-4 lg:gap-2 lg:px-6">
    <Sidebar.Trigger class="-ml-1" />
    <Separator orientation="vertical" class="mx-2 data-[orientation=vertical]:h-4" />
    <Breadcrumb.Root>
      <Breadcrumb.List>
        <Breadcrumb.Item>
          {#if route.page === "projects"}<Breadcrumb.Page>Projects</Breadcrumb.Page>{:else}<Breadcrumb.Link href={projectsHref}>Projects</Breadcrumb.Link>{/if}
        </Breadcrumb.Item>
        {#if pageTitle}
          <Breadcrumb.Separator />
          <Breadcrumb.Item><Breadcrumb.Page>{pageTitle}</Breadcrumb.Page></Breadcrumb.Item>
        {/if}
        {#if route.page === "project"}
          <Breadcrumb.Separator />
          <Breadcrumb.Item>
            {#if route.section === "overview"}<Breadcrumb.Page>{route.app}</Breadcrumb.Page>{:else}<Breadcrumb.Link href={projectHref(route.app)}>{route.app}</Breadcrumb.Link>{/if}
          </Breadcrumb.Item>
          {#if route.section !== "overview"}
            <Breadcrumb.Separator />
            <Breadcrumb.Item><Breadcrumb.Page>{sectionTitle[route.section]}</Breadcrumb.Page></Breadcrumb.Item>
          {/if}
        {/if}
      </Breadcrumb.List>
    </Breadcrumb.Root>
    <div class="ml-auto flex items-center gap-2">
      <Badge variant={healthy > 0 ? "outline" : "secondary"} class="gap-1.5">
        <span class="size-1.5 rounded-full {cluster.error ? 'bg-destructive' : healthy > 0 ? 'bg-emerald-500' : 'bg-muted-foreground'}"></span>
        {status}
      </Badge>
      <Button variant="ghost" size="sm" class="hidden sm:flex" href="#/cluster">Cluster</Button>
      <TokenDialog />
      <SettingsDialog />
    </div>
  </div>
</header>
