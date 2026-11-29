<!-- @organism IssueDetail — one issue, open: its title to type over, who it is assigned to as a choice of the people and agents, who reported it and who changed it last, the kind of work it is, its priority and its column as pop-up choices, what is known about it to write, and the way to delete it, after an alert asks -->
<script lang="ts">
  import { tick } from 'svelte'
  type Issue = VosApp.Projects.Issue
  type IssueType = VosApp.Projects.IssueType
  type Priority = VosApp.Projects.Priority
  type Status = VosApp.Projects.Status
  import { PRIORITIES, STATUSES, TYPES } from '../lib/catalog'
  import { moment } from '../lib/dates'
  import { UNKNOWN, type Who } from '@vos/kit/members'
  import type { IssueChanges } from '../lib/projects.svelte'

  interface Props {
    issue: Issue
    /** Who it is assigned to, who reported it and who changed it last, as they are now; left out for nobody. */
    assignee?: Who
    reporter?: Who
    changedBy?: Who
    /** Who it can be assigned to: the active members, the people first, then the agents. */
    assignable: readonly Who[]
    /** What the way back is called: where the issue was opened from. */
    from: string
    onchange: (issue: Issue, changes: IssueChanges) => void
    onremove: (issue: Issue) => void
    onback: () => void
  }

  let { issue, assignee, reporter, changedBy, assignable, from, onchange, onremove, onback }: Props = $props()

  // the pickers take lists they may keep: copies of the constant ones
  const choices = (of: readonly { value: string; label: string }[]): { value: string; label: string }[] =>
    of.map(({ value, label }) => ({ value, label }))
  const types = choices(TYPES)
  const priorities = choices(PRIORITIES)
  const statuses = choices(STATUSES)

  // Nobody, then who can be assigned. An assignee who can no longer be (no longer active, or named by an id that names
  // nobody now) stays shown, as a choice that cannot be made again.
  const assignees = $derived.by(() => {
    const options: { value: string; label: string; disabled?: boolean }[] = [
      { value: '', label: 'Unassigned' },
      ...assignable.map((who) => ({ value: who.id, label: who.agent ? `${who.name} (agent)` : who.name }))
    ]
    if (assignee && !assignable.some((who) => who.id === assignee.id))
      options.push({ value: assignee.id, label: assignee.state === 'unknown' ? UNKNOWN : `${assignee.name} (no longer active)`, disabled: true })
    return options
  })

  /** What a member did, and what they are when it is not plain: an agent, no longer active. */
  const line = (who: Who, what = ''): string =>
    [what, who.agent ? 'Agent' : '', who.state === 'deactivated' ? 'No longer active' : ''].filter(Boolean).join(' · ')

  let asking = $state<number | null>(null)
  let trash = $state<HTMLElement>()

  /** Cancelling the alert puts the focus back on the button that asked. */
  async function kept(button: HTMLElement | undefined): Promise<void> {
    asking = null
    await tick()
    button?.shadowRoot?.querySelector<HTMLElement>('button')?.focus()
  }
  const confirming = $derived(asking === issue.id)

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
    else onchange(issue, { title })
  }
</script>

<section class="issue" aria-label="Issue {issue.key}">
  <header class="bar">
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="plain" bar hit label="Back to {from}" onclick={onback} data-testid="projects-issue-back">
      <ui-icon slot="icon" name="chevron.left"></ui-icon>
      {from}
    </ui-button>
    <h1 data-testid="projects-issue-key">{issue.key}</h1>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button
      variant="plain"
      square
      bar
      hit
      label="Delete the issue"
      bind:this={trash}
      title="Delete the issue"
      disabled={confirming}
      onclick={() => (asking = issue.id)}
      data-testid="projects-issue-remove"
    >
      <ui-icon slot="icon" name="trash"></ui-icon>
    </ui-button>
  </header>
  {#if confirming}
    <ui-alert
      open
      destructive
      action-label="Delete"
      heading="Delete “{issue.title}”?"
      message="It cannot be brought back."
      data-testid="projects-issue-confirm"
      oncancel={() => void kept(trash)}
      onconfirm={() => {
        asking = null
        onremove(issue)
      }}
    ></ui-alert>
  {/if}
  <div class="scroll">
    <ui-list label="Issue {issue.key}">
      <ui-section>
        <ui-row>
          <form
            onsubmit={(e) => {
              e.preventDefault()
              rename()
            }}
          >
            <ui-text-field
              variant="bare"
              label="Title"
              autocomplete="off"
              enterkeyhint="done"
              maxlength={200}
              value={title}
              oninput={(e) => type({ title: (e.currentTarget as unknown as { value: string }).value })}
              onchange={rename}
              data-testid="projects-issue-title"
            ></ui-text-field>
          </form>
        </ui-row>
      </ui-section>
      <ui-section header="People">
        <ui-row
          heading="Assignee"
          subheading={assignee ? line(assignee) || undefined : undefined}
          icon={assignee ? undefined : 'person'}
          data-testid="projects-issue-assignee-row"
        >
          {#if assignee}
            <ui-avatar slot="leading" name={assignee.name} avatar={assignee.avatar} agent={assignee.agent} size={29} aria-hidden="true"></ui-avatar>
          {/if}
          <ui-picker
            slot="trailing"
            variant="bare"
            label="Assignee"
            options={assignees}
            value={assignee?.id ?? ''}
            onchange={(e) => onchange(issue, { assignee: e.detail.value })}
            data-testid="projects-issue-assignee"
          ></ui-picker>
        </ui-row>
        {#if reporter}
          <ui-row heading={reporter.name} subheading={line(reporter, 'Reported it')} data-testid="projects-issue-reporter">
            <ui-avatar slot="leading" name={reporter.name} avatar={reporter.avatar} agent={reporter.agent} size={29} aria-hidden="true"></ui-avatar>
          </ui-row>
        {/if}
        {#if changedBy}
          <ui-row heading={changedBy.name} subheading={line(changedBy, 'Changed it last')} data-testid="projects-issue-changed-by">
            <ui-avatar slot="leading" name={changedBy.name} avatar={changedBy.avatar} agent={changedBy.agent} size={29} aria-hidden="true"></ui-avatar>
          </ui-row>
        {/if}
      </ui-section>
      <ui-section>
        <ui-row heading="Status">
          <ui-picker
            slot="trailing"
            variant="bare"
            label="Status"
            options={statuses}
            value={issue.status}
            onchange={(e) => onchange(issue, { status: e.detail.value as Status })}
            data-testid="projects-issue-status"
          ></ui-picker>
        </ui-row>
        <ui-row heading="Type">
          <ui-picker
            slot="trailing"
            variant="bare"
            label="Type"
            options={types}
            value={issue.type}
            onchange={(e) => onchange(issue, { type: e.detail.value as IssueType })}
            data-testid="projects-issue-type"
          ></ui-picker>
        </ui-row>
        <ui-row heading="Priority">
          <ui-picker
            slot="trailing"
            variant="bare"
            label="Priority"
            options={priorities}
            value={issue.priority}
            onchange={(e) => onchange(issue, { priority: e.detail.value as Priority })}
            data-testid="projects-issue-priority"
          ></ui-picker>
        </ui-row>
      </ui-section>
    </ui-list>
    <ui-list label="Description of {issue.key}">
      <ui-section header="Description" footer="Edited {moment(issue.updated)}" data-testid="projects-issue-edited">
        <ui-row>
          <ui-text-area
            variant="bare"
            label="Description"
            placeholder="What is known about it"
            maxlength={5000}
            rows={6}
            value={description}
            oninput={(e) => type({ description: (e.currentTarget as unknown as { value: string }).value })}
            onchange={() => onchange(issue, { description })}
            data-testid="projects-issue-description"
          ></ui-text-area>
        </ui-row>
      </ui-section>
    </ui-list>
  </div>
</section>

<style>
  .issue {
    box-sizing: border-box;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
  }
  /* the key is centred on the bar: the way back and the delete take a column each */
  .bar {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    gap: 8px;
    min-height: 44px;
    /* a bar item draws 4px inside its box: 12 + 4 keeps its text 16 from the edge */
    padding: 0 12px;
  }
  .bar > ui-button:first-child {
    justify-self: start;
  }
  .bar > ui-button:last-child {
    justify-self: end;
  }
  h1 {
    margin: 0;
    text-align: center;
    font: var(--type-headline);
    letter-spacing: var(--tracking-body);
    font-variant-numeric: tabular-nums;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    /* a field the focus scrolls into view keeps its ring inside the box */
    scroll-padding: 16px;
    padding-block: 8px 16px;
  }
  form {
    flex: 1;
    min-width: 0;
  }
  ui-text-field {
    display: block;
  }
  ui-text-area {
    flex: 1;
    min-width: 0;
  }
</style>
