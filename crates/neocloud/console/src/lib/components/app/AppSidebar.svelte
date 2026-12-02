<script lang="ts">
  import {
    IconArrowLeft, IconCode, IconDatabase, IconHistory, IconHome, IconKey, IconLayoutGrid, IconLock, IconPlug,
    IconServer2, IconStack2, IconTable, IconTerminal2,
  } from "@tabler/icons-svelte-runes";
  import type { Component } from "svelte";
  import * as Sidebar from "$lib/components/ui/sidebar";
  import { Badge } from "$lib/components/ui/badge";
  import Logo from "./Logo.svelte";
  import { poll } from "$lib/poll.svelte";
  import { type Section, projectHref, projectsHref, router } from "$lib/route.svelte";
  import type { Project } from "$lib/types";

  const route = $derived(router.route);
  const app = $derived(route.page === "project" ? route.app : null);
  const projects = poll<{ projects: Project[] }>(() => (app ? "/api/projects" : null), 10_000);
  const project = $derived(projects.data?.projects.find((p) => p.name === app));
  const is = (section: Section) => route.page === "project" && route.section === section;

  type Item = { href: string; icon: Component; label: string; active: boolean };
  const groups = $derived<{ label: string; items: Item[] }[]>(
    app
      ? [
          { label: "Build", items: [
            { href: projectHref(app), icon: IconHome, label: "Overview", active: is("overview") },
            { href: projectHref(app, "code"), icon: IconCode, label: "Code", active: is("code") },
            { href: projectHref(app, "deployments"), icon: IconHistory, label: "Deployments", active: is("deployments") },
            { href: projectHref(app, "environment"), icon: IconLock, label: "Environment", active: is("environment") },
          ] },
          { label: "Data", items: [
            { href: projectHref(app, "kv"), icon: IconKey, label: "Key-value", active: is("kv") },
            { href: projectHref(app, "sql"), icon: IconTable, label: "SQL", active: is("sql") },
          ] },
          { label: "Activity", items: [
            { href: projectHref(app, "queues"), icon: IconStack2, label: "Queues", active: is("queues") },
            { href: projectHref(app, "logs"), icon: IconTerminal2, label: "Logs", active: is("logs") },
          ] },
        ]
      : [
          { label: "Console", items: [
            { href: projectsHref, icon: IconLayoutGrid, label: "Projects", active: route.page === "projects" },
            { href: "#/cluster", icon: IconServer2, label: "Cluster", active: route.page === "cluster" },
            { href: "#/adapters", icon: IconPlug, label: "Adapters", active: route.page === "adapters" },
          ] },
        ],
  );
</script>

<Sidebar.Root collapsible="offcanvas" variant="inset">
  <Sidebar.Header>
    <Sidebar.Menu>
      <Sidebar.MenuItem>
        <Sidebar.MenuButton size="lg" class="data-[slot=sidebar-menu-button]:p-1.5!">
          {#snippet child({ props })}
            <a href={projectsHref} {...props}><Logo markClass="size-9" /></a>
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
              {#snippet child({ props })}<a href={projectsHref} {...props}><IconArrowLeft />All projects</a>{/snippet}
            </Sidebar.MenuButton>
          </Sidebar.MenuItem>
        </Sidebar.Menu>
      </Sidebar.Group>
      <Sidebar.Group class="pt-0">
        <div class="flex items-center gap-2 rounded-lg border bg-sidebar-accent/40 px-3 py-2">
          <div class="flex size-8 shrink-0 items-center justify-center rounded-md bg-gradient-to-br from-violet-600 to-fuchsia-600 text-sm font-bold uppercase text-white">{app[0]}</div>
          <div class="min-w-0">
            <div class="truncate text-sm font-semibold">{app}</div>
            <div class="truncate font-mono text-[11px] text-muted-foreground">{project?.revision ?? "not deployed"}</div>
          </div>
        </div>
      </Sidebar.Group>
    {/if}
    {#each groups as group (group.label)}
      <Sidebar.Group>
        <Sidebar.GroupLabel>{group.label}</Sidebar.GroupLabel>
        <Sidebar.GroupContent>
          <Sidebar.Menu>
            {#each group.items as item (item.href)}
              <Sidebar.MenuItem>
                <Sidebar.MenuButton isActive={item.active} tooltipContent={item.label}>
                  {#snippet child({ props })}<a href={item.href} {...props}><item.icon />{item.label}</a>{/snippet}
                </Sidebar.MenuButton>
              </Sidebar.MenuItem>
            {/each}
          </Sidebar.Menu>
        </Sidebar.GroupContent>
      </Sidebar.Group>
    {/each}
    {#if app}
      <Sidebar.Group>
        <Sidebar.GroupLabel>Platform</Sidebar.GroupLabel>
        <Sidebar.GroupContent>
          <Sidebar.Menu>
            <Sidebar.MenuItem>
              <Sidebar.MenuButton tooltipContent="Cluster">
                {#snippet child({ props })}<a href="#/cluster" {...props}><IconServer2 />Cluster</a>{/snippet}
              </Sidebar.MenuButton>
            </Sidebar.MenuItem>
          </Sidebar.Menu>
        </Sidebar.GroupContent>
      </Sidebar.Group>
    {/if}
  </Sidebar.Content>
  <Sidebar.Footer>
    <Badge variant="outline" class="w-fit gap-1 text-[10px] text-muted-foreground"><IconDatabase class="size-3" />Luau on the neoc VM</Badge>
  </Sidebar.Footer>
</Sidebar.Root>
