<!-- @page ProjectsPage — the whole app: the projects beside the one that is shown (its board, its issues or its pages, or the issue or the page that is open), or one of the two in a narrow window; driven by one window's Projects state -->
<script lang="ts">
  import { tick } from 'svelte'
  import ProjectForm from '../molecules/ProjectForm.svelte'
  import Board from '../organisms/Board.svelte'
  import IssueDetail from '../organisms/IssueDetail.svelte'
  import IssueList from '../organisms/IssueList.svelte'
  import PageList from '../organisms/PageList.svelte'
  import PageView from '../organisms/PageView.svelte'
  import ProjectHeader from '../organisms/ProjectHeader.svelte'
  import ProjectSidebar from '../organisms/ProjectSidebar.svelte'
  import type { Projects } from '../lib/projects.svelte'

  interface Props {
    /** This window's state; the composition root builds it with the real `api` and `host`, a story with a fake. */
    projects: Projects
  }

  let { projects }: Props = $props()

  // in a window too narrow for both, the split view shows one column: the kit says when, the same for every app
  let narrow = $state(false)

  $effect(() => {
    void projects.load()
    return projects.listen()
  })

  let main = $state<HTMLElement>()
  /** Put the focus on the control a kit element holds (its button or its input), or on the element itself. */
  function focusOn(testid: string): void {
    const host = main?.querySelector<HTMLElement>(`[data-testid="${testid}"]`)
    const inner = host?.shadowRoot?.querySelector<HTMLElement>('button, input, textarea')
    ;(inner ?? host)?.focus()
  }

  // The focus goes back to New Project when the form closes, or to the project that was added (the form puts it in
  // its first field when it opens); and to Edit when the page has been rewritten or given up.
  /** Delete a project; the focus goes to the project shown instead, or to New Project (never to the page). */
  async function remove(project: VosApp.Projects.Project): Promise<void> {
    await projects.removeProject(project)
    await tick()
    const next = projects.project
    focusOn(next ? `projects-project-${next.key}` : 'projects-new')
  }

  // A view that opens takes the focus (its Back button); when it closes the focus goes back to the row that opened it,
  // or, if that is gone (deleted), to the field for the next one.
  let issueWas: { id: number; key: string } | null = null
  $effect(() => {
    const open = projects.issue ? { id: projects.issue.id, key: projects.issue.key } : null
    const was = issueWas
    issueWas = open
    if (open && open.id !== was?.id) void tick().then(() => focusOn('projects-issue-back'))
    else if (!open && was)
      void tick().then(() => {
        const row = projects.tab === 'issues' ? `projects-issue-row-${was.key}` : `projects-card-${was.key}`
        focusOn(main?.querySelector(`[data-testid="${row}"]`) ? row : 'projects-new-issue-input')
      })
  })
  let pageWas: number | null = null
  $effect(() => {
    const open = projects.page?.page.id ?? null
    const was = pageWas
    pageWas = open
    if (open !== null && open !== was) void tick().then(() => projects.edit === null && focusOn('projects-page-back'))
    else if (open === null && was !== null)
      void tick().then(() => {
        const row = `projects-page-row-${was}`
        focusOn(main?.querySelector(`[data-testid="${row}"]`) ? row : 'projects-new-page-input')
      })
  })
  let formWas = false
  let editWas = false
  $effect(() => {
    const open = projects.form !== null
    const key = projects.project?.key
    if (formWas && !open) void tick().then(() => focusOn(projects.project && !projects.browsing ? `projects-project-${key}` : 'projects-new'))
    formWas = open
  })
  $effect(() => {
    const editing = projects.edit !== null
    if (editWas && !editing) void tick().then(() => focusOn('projects-page-edit'))
    editWas = editing
  })
</script>

<main class="projects" bind:this={main} data-testid="projects-app">
  <ui-split-view column={projects.browsing ? 'sidebar' : 'detail'} oncollapsedchange={(e) => (narrow = e.detail.collapsed)}>
    <div slot="sidebar">
      <ProjectSidebar
        projects={projects.projects}
        open={projects.open}
        selected={narrow ? undefined : projects.project?.id}
        onselect={(project) => projects.select(project)}
        onnew={() => projects.begin()}
      />
    </div>
    <div>
      {#if projects.form}
        <ProjectForm
          draft={projects.form}
          problems={projects.problems}
          ready={projects.ready}
          refused={projects.refused}
          busy={projects.busy}
          ondraft={(change) => projects.draft(change)}
          onadd={() => void projects.addProject()}
          oncancel={() => projects.cancel()}
        />
      {:else if projects.issue}
        <IssueDetail
          issue={projects.issue}
          assignee={projects.who(projects.issue.assignee)}
          reporter={projects.who(projects.issue.reporter)}
          changedBy={projects.who(projects.issue.updated_by)}
          assignable={projects.assignable}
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
        <div class="project">
          <ProjectHeader
            project={projects.project}
            tab={projects.tab}
            back={narrow}
            ontab={(tab) => projects.show(tab)}
            onremove={(project) => void remove(project)}
            onback={() => projects.back()}
          />
          <div class="part">
            {#if projects.tab === 'board'}
              <Board
                columns={projects.columns}
                who={(id) => projects.who(id)}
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
          </div>
        </div>
      {:else if projects.loaded}
        <div class="none">
          <ui-empty-state
            icon="rectangle.stack"
            heading="No Projects"
            message="A project keeps issues on a board and pages of writing beside them."
            data-testid="projects-empty"
          >
            <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <ui-button slot="action" hit onclick={() => projects.begin()} data-testid="projects-empty-new">New Project</ui-button>
          </ui-empty-state>
        </div>
      {/if}
    </div>
  </ui-split-view>
  {#if projects.form}
    <!-- the form's own question: with something typed, Cancel and Escape ask first (the kit puts the focus back on Cancel) -->
    <ui-action-sheet
      open={projects.leavingForm}
      anchor="projects-form-cancel"
      heading="You have unsaved changes."
      options={[
        { value: 'discard', label: 'Discard Changes', destructive: true },
        { value: 'keep', label: 'Keep Editing' }
      ]}
      onchoose={(e: CustomEvent<{ value: string }>) => (e.detail.value === 'discard' ? projects.close() : (projects.leavingForm = false))}
      oncancel={() => (projects.leavingForm = false)}
      data-testid="projects-form-discard"
    ></ui-action-sheet>
  {/if}
  {#if projects.edit}
    <ui-action-sheet
      open={projects.leavingEdit}
      anchor="projects-page-cancel"
      heading="You have unsaved changes."
      options={[
        { value: 'discard', label: 'Discard Changes', destructive: true },
        { value: 'keep', label: 'Keep Editing' }
      ]}
      onchoose={(e: CustomEvent<{ value: string }>) => (e.detail.value === 'discard' ? projects.discard() : (projects.leavingEdit = false))}
      oncancel={() => (projects.leavingEdit = false)}
      data-testid="projects-page-discard"
    ></ui-action-sheet>
  {/if}
  <!-- why the last call failed (the backend's own sentence, or the host's), whichever column is in front -->
  {#if projects.failure}
    <ui-banner tone="error" data-testid="projects-failure">{projects.failure}</ui-banner>
  {/if}
</main>

<style>
  .projects {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--bg-grouped);
    color: var(--label);
    font: var(--type-body);
  }
  ui-split-view {
    flex: 1;
  }
  .project {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .part {
    flex: 1;
    min-height: 0;
  }
  .none {
    height: 100%;
    display: grid;
    place-items: center;
  }
</style>
