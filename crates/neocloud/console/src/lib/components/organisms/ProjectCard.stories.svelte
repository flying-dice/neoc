<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import ProjectCard from "./ProjectCard.svelte";
  import { projectViews } from "$lib/data/mocks/fixtures";

  /** A project on the projects page. */
  const { Story } = defineMeta({ title: "Organisms/ProjectCard", component: ProjectCard, render: narrow });
</script>

{#snippet narrow(args: { project: (typeof projectViews)[number] })}
  <div class="w-96"><ProjectCard {...args} /></div>
{/snippet}

<Story name="Live from GitHub" args={{ project: projectViews[0]! }} />
<Story name="Update available (GitLab)" args={{ project: { ...projectViews[1]!, heldRelease: null } }} />
<Story name="Draft" args={{ project: projectViews[2]! }} />
<Story name="Sync failed" args={{ project: projectViews[3]! }} />
<Story name="Release needs approval" args={{ project: projectViews[1]! }} />
<Story name="Modules to grant" args={{ project: { ...projectViews[0]!, pendingModules: ["neocloud:sql"] } }} />
<Story name="In a namespace" args={{ project: projectViews[4]! }} />
<Story name="In a namespace, longest names" args={{ project: { ...projectViews[4]!, app: "development00001~a-long-application-name-that-fills-the-card-xyz", name: "a-long-application-name-that-fills-the-card-xyz", namespace: "development00001" } }} />
<Story name="Both waiting" args={{ project: { ...projectViews[1]!, pendingModules: ["neocloud:sql", "@neoc/http"] } }} />
