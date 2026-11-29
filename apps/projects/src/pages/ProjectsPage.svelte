<!-- @page ProjectsPage — the whole app: the projects beside the one that is shown (its board, its issues or its pages, or the issue or the page that is open), or one of the two in a narrow window; driven by one window's Projects state -->
<script lang="ts">
  import { Block, Button, Page, View } from 'framework7-svelte'
  import { tick } from 'svelte'
  import ProjectForm from '../molecules/ProjectForm.svelte'
  import Question from '../molecules/Question.svelte'
  import Board from '../organisms/Board.svelte'
  import IssueDetail from '../organisms/IssueDetail.svelte'
  import IssueList from '../organisms/IssueList.svelte'
  import PageList from '../organisms/PageList.svelte'
  import PageView from '../organisms/PageView.svelte'
  import ProjectHeader from '../organisms/ProjectHeader.svelte'
  import ProjectSidebar from '../organisms/ProjectSidebar.svelte'
  import Framework7Frame from '../templates/Framework7Frame.svelte'
  import { focusOn } from '../lib/framework7'
  import type { ProjectDraft, Projects } from '../lib/projects.svelte'

  interface Props {
    /** This window's state; the composition root builds it with the real `api` and `host`, a story with a fake. */
    projects: Projects
  }

  let { projects }: Props = $props()

  // in a window too narrow for both columns, one is shown at a time, as iPadOS's split view does
  let width = $state(0)
  const narrow = $derived(width > 0 && width < 700)

  $effect(() => {
    void projects.load()
    return projects.listen()
  })

  let main = $state<HTMLElement>()

  /** Delete a project; the focus goes to the project shown instead, or to New Project (never to the page). */
  async function remove(project: VosApp.Projects.Project): Promise<void> {
    await projects.removeProject(project)
    await tick()
    const next = projects.project
    focusOn(main, next ? `projects-project-${next.key}` : 'projects-new')
  }

  // A view that opens takes the focus (its Back button); when it closes the focus goes back to the row that opened it,
  // or, if that is gone (deleted), to the field for the next one.
  let issueWas: { id: number; key: string } | null = null
  $effect(() => {
    const open = projects.issue ? { id: projects.issue.id, key: projects.issue.key } : null
    const was = issueWas
    issueWas = open
    if (open && open.id !== was?.id) void tick().then(() => focusOn(main, 'projects-issue-back'))
    else if (!open && was)
      void tick().then(() => {
        const row = projects.tab === 'issues' ? `projects-issue-row-${was.key}` : `projects-card-${was.key}`
        focusOn(main, main?.querySelector(`[data-testid="${row}"]`) ? row : 'projects-new-issue-input')
      })
  })
  let pageWas: number | null = null
  $effect(() => {
    const open = projects.page?.page.id ?? null
    const was = pageWas
    pageWas = open
    if (open !== null && open !== was) void tick().then(() => projects.edit === null && focusOn(main, 'projects-page-back'))
    else if (open === null && was !== null)
      void tick().then(() => {
        const row = `projects-page-row-${was}`
        focusOn(main, main?.querySelector(`[data-testid="${row}"]`) ? row : 'projects-new-page-input')
      })
  })
  // The focus goes back to New Project when the form closes, or to the project that was added; and to Edit when the
  // page has been rewritten or given up.
  let formWas = false
  let editWas = false
  $effect(() => {
    const open = projects.form !== null
    const key = projects.project?.key
    if (formWas && !open) void tick().then(() => focusOn(main, projects.project && !projects.browsing ? `projects-project-${key}` : 'projects-new'))
    formWas = open
  })
  $effect(() => {
    const editing = projects.edit !== null
    if (editWas && !editing) void tick().then(() => focusOn(main, 'projects-page-edit'))
    editWas = editing
  })

  // the form sheet keeps what it last showed while it slides away
  let form = $state<ProjectDraft>({ name: '', key: '' })
  $effect(() => {
    if (projects.form) form = projects.form
  })
</script>

<Framework7Frame>
  <div class="projects" class:narrow bind:clientWidth={width} bind:this={main} data-testid="projects-app">
    <View init={false} class="column sidebar-column{narrow && !projects.browsing ? ' hidden' : ''}">
      <ProjectSidebar
        projects={projects.projects}
        open={projects.open}
        selected={narrow ? undefined : projects.project?.id}
        onselect={(project) => projects.select(project)}
        onnew={() => projects.begin()}
      />
    </View>
    <View init={false} class="column detail-column{narrow && projects.browsing ? ' hidden' : ''}">
      {#if projects.issue}
        <IssueDetail
          issue={projects.issue}
          from={projects.tab === 'issues' ? 'Issues' : 'Board'}
          onchange={(issue, changes) => void projects.changeIssue(issue, changes)}
          onremove={(issue) => void projects.removeIssue(issue)}
          onback={() => projects.closeIssue()}
        />
      {:else if projects.page}
        <PageView
          leaf={projects.page}
          body={projects.body}
          edit={projects.edit}
          subpages={projects.subpages}
          draft={projects.pageDraft}
          onrewrite={() => projects.rewrite()}
          ontype={(change) => projects.type(change)}
          onsave={() => void projects.save()}
          oncancel={() => projects.cancelEdit()}
          onremove={(page) => void projects.removePage(page)}
          onopen={(page) => void projects.openPage(page)}
          ondraft={(text) => (projects.pageDraft = text)}
          onadd={() => void projects.addPage()}
          onback={() => void projects.closePage()}
        />
      {:else if projects.project}
        <Page class="project" subnavbar>
          {#snippet fixedContent()}
            <ProjectHeader
              project={projects.project!}
              tab={projects.tab}
              back={narrow}
              ontab={(tab) => projects.show(tab)}
              onremove={(project) => void remove(project)}
              onback={() => projects.back()}
            />
          {/snippet}
          {#if projects.tab === 'board'}
            <Board
              columns={projects.columns}
              draft={projects.issueDraft}
              onopen={(issue) => projects.openIssue(issue)}
              onmove={(issue, status) => void projects.move(issue, status)}
              ondraft={(text) => (projects.issueDraft = text)}
              onadd={() => void projects.addIssue()}
            />
          {:else if projects.tab === 'issues'}
            <IssueList
              issues={projects.issues}
              draft={projects.issueDraft}
              onopen={(issue) => projects.openIssue(issue)}
              ondraft={(text) => (projects.issueDraft = text)}
              onadd={() => void projects.addIssue()}
            />
          {:else}
            <PageList
              pages={projects.pages}
              draft={projects.pageDraft}
              onopen={(page) => void projects.openPage(page)}
              ondraft={(text) => (projects.pageDraft = text)}
              onadd={() => void projects.addPage()}
            />
          {/if}
        </Page>
      {:else}
        <Page class="nothing" noNavbar>
          {#if projects.loaded}
            <Block class="empty" data-testid="projects-empty">
              <p class="heading">No Projects</p>
              <p>A project keeps issues on a board and pages of writing beside them.</p>
              <Button fill round class="start" onclick={() => projects.begin()} data-testid="projects-empty-new">New Project</Button>
            </Block>
          {/if}
        </Page>
      {/if}
    </View>
    <!-- why the last call failed (the backend's own sentence, or the host's), whichever column is in front -->
    {#if projects.failure}
      <Block strong inset class="failure" role="alert" data-testid="projects-failure">{projects.failure}</Block>
    {/if}
  </div>
  <ProjectForm
    open={projects.form !== null}
    draft={form}
    problems={projects.problems}
    ready={projects.ready}
    refused={projects.refused}
    busy={projects.busy}
    ondraft={(change) => projects.draft(change)}
    onadd={() => void projects.addProject()}
    oncancel={() => projects.cancel()}
  />
  <!-- the form's and the editor's own question: with something typed, Cancel and Escape ask first -->
  <Question
    open={projects.leavingForm}
    heading="You have unsaved changes."
    action="Discard Changes"
    keep="Keep Editing"
    testid="projects-form-discard"
    confirm="discard"
    cancel="keep"
    onconfirm={() => projects.close()}
    oncancel={() => (projects.leavingForm = false)}
  />
  <Question
    open={projects.leavingEdit}
    heading="You have unsaved changes."
    action="Discard Changes"
    keep="Keep Editing"
    testid="projects-page-discard"
    confirm="discard"
    cancel="keep"
    onconfirm={() => projects.discard()}
    oncancel={() => (projects.leavingEdit = false)}
  />
</Framework7Frame>

<style>
  .projects {
    position: relative;
    display: flex;
    height: 100%;
  }
  .projects :global(.column) {
    flex: 1;
    min-width: 0;
  }
  /* the projects keep the width of an iPad's sidebar; a narrow window gives the one column it shows all of it */
  .projects:not(.narrow) :global(.sidebar-column) {
    flex: none;
    width: 320px;
    border-right: 1px solid var(--f7-list-outline-border-color, rgba(0, 0, 0, 0.12));
  }
  .projects :global(.column.hidden) {
    display: none;
  }
  .projects :global(.empty) {
    margin-top: 30vh;
    text-align: center;
    color: var(--f7-block-footer-text-color);
  }
  .projects :global(.empty .heading) {
    margin-bottom: 4px;
    font-size: 22px;
    font-weight: 700;
    color: var(--f7-text-color);
  }
  .projects :global(.empty .start) {
    display: inline-flex;
    width: auto;
    margin-top: 8px;
    padding-inline: 20px;
  }
  .projects :global(.failure) {
    position: absolute;
    inset: auto 0 0;
    z-index: 6000;
    color: var(--f7-input-error-text-color);
  }
</style>
