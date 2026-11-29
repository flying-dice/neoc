<!-- @organism ProjectSidebar — the projects, a row each as an iPad sidebar has them (its icon, its name and how many of its issues are still open), and the button that starts a new one; a tap on a project shows it -->
<script lang="ts">
  import { Block, Icon, Link, List, ListItem, Navbar, NavRight, Page } from 'framework7-svelte'
  type Project = VosApp.Projects.Project
  import { colorOf } from '../lib/framework7'

  interface Props {
    projects: readonly Project[]
    /** How many issues are still open in each project, by the project's id. */
    open: ReadonlyMap<number, number>
    /** The id of the project that is shown; none is marked when left out (a narrow window showing only the projects). */
    selected?: number
    onselect: (project: Project) => void
    onnew: () => void
  }

  let { projects, open, selected, onselect, onnew }: Props = $props()
</script>

<Page class="sidebar" navbarLarge>
  {#snippet fixedContent()}
    <Navbar large title="Projects">
      <NavRight>
        <Link aria-label="New Project" title="New Project" onclick={onnew} data-testid="projects-new">
          <Icon f7="plus" aria-hidden="true" />
        </Link>
      </NavRight>
    </Navbar>
  {/snippet}
  {#if projects.length > 0}
    <List menuList data-testid="projects-list">
      {#each projects as project (project.id)}
        <ListItem
          link="#"
          title={project.name}
          after={String(open.get(project.id) ?? 0)}
          selected={selected === project.id}
          aria-current={selected === project.id ? 'true' : undefined}
          onclick={() => onselect(project)}
          data-testid="projects-project-{project.key}"
        >
          {#snippet media()}
            <!-- the project's colour, except on the row that is shown, whose icon takes the row's own colour -->
            <Icon f7="rectangle_stack_fill" size={22} color={selected === project.id ? undefined : colorOf(project.color)} aria-hidden="true" />
          {/snippet}
        </ListItem>
      {/each}
    </List>
  {:else}
    <Block data-testid="projects-list-empty">No Projects</Block>
  {/if}
</Page>
