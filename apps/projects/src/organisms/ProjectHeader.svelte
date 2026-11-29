<!-- @organism ProjectHeader — the bar of the project that is shown: its name, with its key under it, the control that picks its board, its issues or its pages, and the way to delete it, after an action sheet asks -->
<script lang="ts">
  import { Button, Icon, Link, Navbar, NavLeft, NavRight, NavTitle, Segmented, Subnavbar } from 'framework7-svelte'
  import { tick } from 'svelte'
  type Project = VosApp.Projects.Project
  import Question from '../molecules/Question.svelte'
  import { TABS, type Tab } from '../lib/catalog'
  import { focusOn } from '../lib/framework7'

  interface Props {
    project: Project
    tab: Tab
    /** Show the way back to the projects (a window too narrow for both). */
    back?: boolean
    ontab: (tab: Tab) => void
    onremove: (project: Project) => void
    onback?: () => void
  }

  let { project, tab, back = false, ontab, onremove, onback }: Props = $props()

  // deleting a project deletes what is in it: the id of the project the person has been asked about
  let asking = $state<number | null>(null)
  const confirming = $derived(asking === project.id)

  /** Keeping the project puts the focus back on the button that asked. */
  async function kept(): Promise<void> {
    asking = null
    await tick()
    focusOn(document, 'projects-delete')
  }
</script>

<Navbar>
  {#if back}
    <NavLeft>
      <Link aria-label="Back to the projects" onclick={onback} data-testid="projects-back">
        <Icon icon="icon-back" aria-hidden="true" />
        <span>Projects</span>
      </Link>
    </NavLeft>
  {/if}
  <NavTitle>
    <span data-testid="projects-title">{project.name}</span>
    <span class="subtitle" data-testid="projects-key">{project.key}</span>
  </NavTitle>
  <NavRight>
    <Link
      color="red"
      aria-label="Delete Project"
      title="Delete Project"
      onclick={() => (asking = project.id)}
      data-testid="projects-delete"
    >
      <Icon f7="trash" aria-hidden="true" />
    </Link>
  </NavRight>
  <Subnavbar>
    <Segmented strong role="group" aria-label="What is shown of the project" data-testid="projects-tab">
      {#each TABS as t (t.value)}
        <Button type="button" active={tab === t.value} aria-pressed={tab === t.value} onclick={() => ontab(t.value)} data-testid="projects-tab-{t.value}">
          {t.label}
        </Button>
      {/each}
    </Segmented>
  </Subnavbar>
</Navbar>
<Question
  open={confirming}
  heading="Delete “{project.name}”?"
  message="Its issues and its pages are deleted with it."
  action="Delete Project"
  testid="projects-confirm"
  onconfirm={() => {
    asking = null
    onremove(project)
  }}
  oncancel={() => void kept()}
/>
