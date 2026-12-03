<script lang="ts">
  import DashboardPage from "$lib/components/templates/DashboardPage.svelte";
  import HeroBanner from "$lib/components/organisms/HeroBanner.svelte";
  import ProjectsToolbar from "$lib/components/organisms/ProjectsToolbar.svelte";
  import ProjectGrid from "$lib/components/organisms/ProjectGrid.svelte";
  import { projectsData } from "$lib/data/projects.svelte";

  const data = projectsData();
</script>

<DashboardPage testid="projects-page">
  <HeroBanner nodes={data.nodes} error={data.clusterError} />
  <ProjectsToolbar count={data.count} bind:query={data.state.query} />
  <ProjectGrid
    projects={data.shown} error={data.error} query={data.state.query} templates={data.templates} kinds={data.kinds}
    creating={data.creating} createFailure={data.createFailure} adding={data.adding} addFailure={data.addFailure}
    oncreate={data.create} onadd={data.addFromReleases} />
</DashboardPage>
