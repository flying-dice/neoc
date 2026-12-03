<script lang="ts">
  import {
    IconArrowLeft, IconCode, IconDatabase, IconHistory, IconPackage, IconHome, IconKey, IconLayoutGrid, IconLock, IconPlug,
    IconServer2, IconStack2, IconTable, IconTerminal2,
  } from "@tabler/icons-svelte-runes";
  import * as Sidebar from "$lib/components/ui/sidebar";
  import { Badge } from "$lib/components/ui/badge";
  import Logo from "../molecules/Logo.svelte";
  import NavGroup, { type NavItem } from "../molecules/NavGroup.svelte";
  import SidebarProject from "../molecules/SidebarProject.svelte";
  import { type ConsolePage, type Route, type Section, clusterHref, consolePages, projectHref, projectsHref, sectionGroups, sections } from "$lib/links";

  /** The console's navigation: the node-wide pages, or the sections of the open project. */
  let { route, revision }: { route: Route; revision?: string | null } = $props();

  const sectionIcons = {
    overview: IconHome, code: IconCode, deployments: IconHistory, releases: IconPackage, environment: IconLock,
    kv: IconKey, sql: IconTable, queues: IconStack2, logs: IconTerminal2,
  } satisfies Record<Section, typeof IconHome>;
  const pageIcons = { cluster: IconServer2, adapters: IconPlug } satisfies Record<ConsolePage, typeof IconHome>;

  const app = $derived(route.page === "project" ? route.app : null);

  const groups = $derived<{ label: string; items: NavItem[] }[]>(
    app
      ? sectionGroups.map((label) => ({
          label,
          items: sections.filter((s) => s.group === label).map((s) => ({
            id: s.id, href: projectHref(app, s.id), icon: sectionIcons[s.id], label: s.title, active: route.page === "project" && route.section === s.id,
          })),
        }))
      : [
          { label: "Console", items: [
            { id: "projects", href: projectsHref, icon: IconLayoutGrid, label: "Projects", active: route.page === "projects" },
            ...consolePages.map((p) => ({ id: p.page, href: p.href, icon: pageIcons[p.page], label: p.title, active: route.page === p.page })),
          ] },
        ],
  );
</script>

<Sidebar.Root data-testid="app-sidebar" collapsible="offcanvas" variant="inset">
  <Sidebar.Header>
    <Sidebar.Menu>
      <Sidebar.MenuItem>
        <Sidebar.MenuButton size="lg" class="data-[slot=sidebar-menu-button]:p-1.5!">
          {#snippet child({ props })}
            <a data-testid="app-sidebar-home" href={projectsHref} {...props}><Logo markClass="size-9" /></a>
          {/snippet}
        </Sidebar.MenuButton>
      </Sidebar.MenuItem>
    </Sidebar.Menu>
  </Sidebar.Header>
  <Sidebar.Content>
    {#if app}
      <Sidebar.Group>
        <Sidebar.Menu>
          <Sidebar.MenuItem>
            <Sidebar.MenuButton tooltipContent="All projects">
              {#snippet child({ props })}<a data-testid="app-sidebar-all-projects" href={projectsHref} {...props}><IconArrowLeft />All projects</a>{/snippet}
            </Sidebar.MenuButton>
          </Sidebar.MenuItem>
        </Sidebar.Menu>
      </Sidebar.Group>
      <Sidebar.Group class="pt-0">
        <SidebarProject name={app} {revision} testid="app-sidebar-project" />
      </Sidebar.Group>
    {/if}
    {#each groups as group (group.label)}
      <NavGroup label={group.label} items={group.items} testid="nav-{group.label.toLowerCase().replace(/[^a-z0-9]+/g, '-')}" />
    {/each}
    {#if app}
      <NavGroup label="Platform" testid="nav-platform" items={[{ id: "cluster", href: clusterHref, icon: IconServer2, label: "Cluster", active: false }]} />
    {/if}
  </Sidebar.Content>
  <Sidebar.Footer>
    <Badge data-testid="app-sidebar-runtime" variant="outline" class="w-fit gap-1 text-[10px] text-muted-foreground"><IconDatabase class="size-3" />Luau on the neoc VM</Badge>
  </Sidebar.Footer>
</Sidebar.Root>
