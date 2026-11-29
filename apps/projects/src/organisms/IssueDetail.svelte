<!-- @organism IssueDetail — one issue, open: its title to type over, the kind of work it is, its priority and its column as choices in a popover, what is known about it to write, and the way to delete it, after an action sheet asks -->
<script lang="ts">
  import { BlockFooter, BlockTitle, Icon, Link, List, ListInput, ListItem, Navbar, NavLeft, NavRight, NavTitle, Page } from 'framework7-svelte'
  import { tick } from 'svelte'
  type Issue = VosApp.Projects.Issue
  type IssueType = VosApp.Projects.IssueType
  type Priority = VosApp.Projects.Priority
  type Status = VosApp.Projects.Status
  import Question from '../molecules/Question.svelte'
  import { PRIORITIES, STATUSES, TYPES } from '../lib/catalog'
  import { moment } from '../lib/dates'
  import { focusOn } from '../lib/framework7'
  import type { IssueChanges } from '../lib/projects.svelte'

  interface Props {
    issue: Issue
    /** What the way back is called: where the issue was opened from. */
    from: string
    onchange: (issue: Issue, changes: IssueChanges) => void
    onremove: (issue: Issue) => void
    onback: () => void
  }

  let { issue, from, onchange, onremove, onback }: Props = $props()

  let asking = $state<number | null>(null)
  const confirming = $derived(asking === issue.id)

  /** Keeping the issue puts the focus back on the button that asked. */
  async function kept(): Promise<void> {
    asking = null
    await tick()
    focusOn(document, 'projects-issue-remove')
  }

  // What is typed in the title and the description is the window's until the backend has it: an answer to an earlier
  // change (a new status) draws the issue again, and must not put back the text that is being typed over.
  let typed = $state<{ issue: number; title: string | null; description: string | null }>({ issue: 0, title: null, description: null })
  const title = $derived(typed.issue === issue.id && typed.title !== null ? typed.title : issue.title)
  const description = $derived(typed.issue === issue.id && typed.description !== null ? typed.description : issue.description)

  function type(change: { title?: string; description?: string }): void {
    typed = { ...(typed.issue === issue.id ? typed : { title: null, description: null }), issue: issue.id, ...change }
  }
  $effect(() => {
    // the backend has what was typed: the issue speaks for itself again
    if (typed.issue !== issue.id) return
    if (typed.title !== null && typed.title.trim() === issue.title) typed.title = null
    if (typed.description !== null && typed.description === issue.description) typed.description = null
  })

  // The title commits when its field is left, and on Enter. It cannot be blank: the field takes back the one it has.
  function rename(): void {
    if (title.trim() === '') type({ title: issue.title })
    else if (title !== issue.title) onchange(issue, { title })
  }

  const valueOf = (e: Event): string => (e.target as HTMLInputElement).value
  // a choice is made in a popover over the row, which closes once it is made
  const choosing = { openIn: 'popover', closeOnSelect: true } as const
</script>

<Page class="issue">
  {#snippet fixedContent()}
    <Navbar>
      <NavLeft>
        <Link aria-label="Back to {from}" onclick={onback} data-testid="projects-issue-back">
          <Icon icon="icon-back" aria-hidden="true" />
          <span>{from}</span>
        </Link>
      </NavLeft>
      <NavTitle><span data-testid="projects-issue-key">{issue.key}</span></NavTitle>
      <NavRight>
        <Link
          color="red"
          aria-label="Delete the issue"
          title="Delete the issue"
          onclick={() => (asking = issue.id)}
          data-testid="projects-issue-remove"
        >
          <Icon f7="trash" aria-hidden="true" />
        </Link>
      </NavRight>
    </Navbar>
  {/snippet}
  <List
    inset
    strong
    form
    onsubmit={(e?: SubmitEvent) => {
      e?.preventDefault()
      rename()
    }}
  >
    <ListInput
      type="text"
      placeholder="Title"
      autocomplete="off"
      enterkeyhint="done"
      maxlength={200}
      value={title}
      oninput={(e?: Event) => type({ title: valueOf(e!) })}
      onblur={rename}
      data-testid="projects-issue-title"
    />
  </List>
  <List inset strong dividers>
    <!-- a choice the backend changes (an agent moves the issue) draws the row again, with what it says now -->
    {#key issue.status}
      <ListItem title="Status" smartSelect smartSelectParams={choosing} data-testid="projects-issue-status">
        <select name="status" value={issue.status} onchange={(e) => onchange(issue, { status: valueOf(e!) as Status })}>
          {#each STATUSES as s (s.value)}<option value={s.value}>{s.label}</option>{/each}
        </select>
      </ListItem>
    {/key}
    {#key issue.type}
      <ListItem title="Type" smartSelect smartSelectParams={choosing} data-testid="projects-issue-type">
        <select name="type" value={issue.type} onchange={(e) => onchange(issue, { type: valueOf(e!) as IssueType })}>
          {#each TYPES as t (t.value)}<option value={t.value}>{t.label}</option>{/each}
        </select>
      </ListItem>
    {/key}
    {#key issue.priority}
      <ListItem title="Priority" smartSelect smartSelectParams={choosing} data-testid="projects-issue-priority">
        <select name="priority" value={issue.priority} onchange={(e) => onchange(issue, { priority: valueOf(e!) as Priority })}>
          {#each PRIORITIES as p (p.value)}<option value={p.value}>{p.label}</option>{/each}
        </select>
      </ListItem>
    {/key}
  </List>
  <BlockTitle>Description</BlockTitle>
  <List inset strong>
    <ListInput
      type="textarea"
      resizable
      placeholder="What is known about it"
      maxlength={5000}
      value={description}
      oninput={(e?: Event) => type({ description: valueOf(e!) })}
      onblur={() => {
        if (description !== issue.description) onchange(issue, { description })
      }}
      data-testid="projects-issue-description"
    />
  </List>
  <BlockFooter data-testid="projects-issue-edited">Edited {moment(issue.updated)}</BlockFooter>
  <Question
    open={confirming}
    heading="Delete “{issue.title}”?"
    message="It cannot be brought back."
    action="Delete Issue"
    testid="projects-issue-confirm"
    onconfirm={() => {
      asking = null
      onremove(issue)
    }}
    oncancel={() => void kept()}
  />
</Page>

<style>
  :global(.issue textarea.resizable) {
    min-height: 120px;
  }
</style>
