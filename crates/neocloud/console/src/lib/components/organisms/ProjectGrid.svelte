<script lang="ts">
  import Failure from "../atoms/Failure.svelte";
  import { Skeleton } from "$lib/components/ui/skeleton";
  import ProjectCard from "./ProjectCard.svelte";
  import NewProjectForm from "./NewProjectForm.svelte";
  import AddFromReleasesForm from "./AddFromReleasesForm.svelte";
  import type { NewSource, ProjectView, SourceKindView } from "$lib/types";

  /** The project cards, with the two "add" forms after them (hidden while searching). */
  let { projects, error, query, templates, kinds, creating, createFailure, adding, addFailure, oncreate, onadd }: {
    /** The projects to show (already filtered by `query`); undefined while loading. */
    projects?: ProjectView[];
    error?: string;
    query: string;
    templates: string[];
    kinds: SourceKindView[];
    creating: boolean;
    createFailure?: string;
    adding: boolean;
    addFailure?: string;
    oncreate: (name: string, template: string) => void;
    onadd: (source: NewSource) => Promise<boolean>;
  } = $props();
</script>

<Failure {error} testid="project-grid-error" />
{#if !projects && !error}
  <div data-testid="project-grid-loading" class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">{#each [0, 1, 2] as i (i)}<Skeleton class="h-44 rounded-xl" />{/each}</div>
{/if}
{#if projects}
  <div data-testid="project-grid" class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
    {#each projects as project (project.name)}
      <ProjectCard {project} />
    {/each}
    {#if !query}
      <NewProjectForm {templates} {creating} failure={createFailure} {oncreate} />
      <AddFromReleasesForm {kinds} {adding} failure={addFailure} {onadd} />
    {/if}
    {#if query && projects.length === 0}
      <p data-testid="project-grid-no-match" class="col-span-full py-8 text-center text-sm text-muted-foreground">No projects match “{query}”.</p>
    {/if}
  </div>
{/if}
