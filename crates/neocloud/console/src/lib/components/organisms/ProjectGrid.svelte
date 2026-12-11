<script lang="ts">
  import Failure from "../atoms/Failure.svelte";
  import EmptyPanel from "../molecules/EmptyPanel.svelte";
  import { Skeleton } from "$lib/components/ui/skeleton";
  import ProjectCard from "./ProjectCard.svelte";
  import type { ProjectView } from "$lib/types";

  /** The project cards, and only those: a loading, failed, empty or no-match state in their place. Adding a project is the toolbar's Add project. */
  let { projects, error, query }: {
    /** The projects to show (already filtered by `query`); undefined while loading. */
    projects?: ProjectView[];
    error?: string;
    query: string;
  } = $props();
</script>

<Failure {error} testid="project-grid-error" />
{#if !projects && !error}
  <div data-testid="project-grid-loading" class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">{#each [0, 1, 2] as i (i)}<Skeleton class="h-44 rounded-xl" />{/each}</div>
{/if}
{#if projects}
  {#if projects.length > 0}
    <div data-testid="project-grid" class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
      {#each projects as project (project.name)}
        <ProjectCard {project} />
      {/each}
    </div>
  {:else if query}
    <EmptyPanel testid="project-grid-no-match" message="No projects match “{query}”." />
  {:else}
    <EmptyPanel testid="project-grid-empty" message="No projects yet. Use Add project to install one from its releases or start one from a template." />
  {/if}
{/if}
