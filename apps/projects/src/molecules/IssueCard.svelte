<!-- @molecule IssueCard — one issue on the board: its title, the kind of work it is, its key and its priority, who it is assigned to, who reported it and who changed it last; a tap opens it, it can be dragged to another column, and a button moves it one column on -->
<script lang="ts">
  type Issue = VosApp.Projects.Issue
  import Member from '../atoms/Member.svelte'
  import { priorityOf, typeOf } from '../lib/catalog'
  import type { Who } from '../lib/members'

  interface Props {
    issue: Issue
    /** Who it is assigned to, who reported it and who changed it last, as they are now; left out for nobody. */
    assignee?: Who
    reporter?: Who
    changedBy?: Who
    /** The name of the column after the one it is in; left out in the last column. */
    next?: string
    onopen: () => void
    /** Move it to the next column. */
    onadvance: () => void
    /** It was picked up to be dragged, or put down. */
    ondrag: (dragging: boolean) => void
  }

  let { issue, assignee, reporter, changedBy, next, onopen, onadvance, ondrag }: Props = $props()

  // an issue is known by its key (WEB-12), which never changes: its test ids are named after it
  const id = $derived(`projects-card-${issue.key}`)
  const type = $derived(typeOf(issue.type))
</script>

<!-- dragging is a shortcut for a pointer: the button on the card and the status in the issue do the same for everyone -->
<li
  class="card"
  draggable="true"
  ondragstart={(e) => {
    e.dataTransfer?.setData('text/plain', issue.key)
    ondrag(true)
  }}
  ondragend={() => ondrag(false)}
  data-testid={id}
>
  <button class="open" type="button" onclick={onopen} data-testid="{id}-open">
    <span class="title" data-testid="{id}-title">{issue.title}</span>
    <span class="about">
      <span class="type" style:color="var(--ios-{type.color})"><ui-icon name={type.icon} size={14} weight={2.5} label={type.label}></ui-icon></span>
      <span class="key" data-testid="{id}-key">{issue.key}</span>
      {#if issue.priority !== 'medium'}
        <span class="priority" class:high={issue.priority === 'high'} data-testid="{id}-priority">{priorityOf(issue.priority).label}</span>
      {/if}
    </span>
    {#if assignee}
      <span class="assignee" data-testid="{id}-assignee">Assigned to <Member who={assignee} /></span>
    {/if}
    {#if reporter || changedBy}
      <span class="by">
        {#if reporter}<span data-testid="{id}-reporter">Reported by <Member who={reporter} size={16} /></span>{/if}
        {#if changedBy}<span data-testid="{id}-changed-by">Changed by <Member who={changedBy} size={16} /></span>{/if}
      </span>
    {/if}
  </button>
  {#if next}
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="plain" size="small" square hit label="Move {issue.key} to {next}" title="Move {issue.key} to {next}" onclick={onadvance} data-testid="{id}-advance">
      <ui-icon slot="icon" name="chevron.right"></ui-icon>
    </ui-button>
  {/if}
</li>

<style>
  .card {
    list-style: none;
    display: flex;
    align-items: center;
    gap: 2px;
    padding-inline-end: 4px;
    border-radius: var(--radius-md);
    background: var(--bg-grouped-secondary);
    box-shadow: var(--shadow-card);
  }
  .open {
    flex: 1;
    min-width: 0;
    min-height: 44px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px 4px 12px 12px;
    border: 0;
    border-radius: var(--radius-md);
    background: none;
    color: var(--label);
    font: var(--type-subheadline);
    text-align: start;
    cursor: pointer;
  }
  .open:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .title {
    overflow-wrap: anywhere;
  }
  .about {
    display: flex;
    align-items: center;
    gap: 8px;
    font: var(--type-caption1);
    color: var(--label-secondary);
    font-variant-numeric: tabular-nums;
  }
  .type {
    display: inline-flex;
  }
  .priority {
    margin-inline-start: auto;
  }
  .priority.high {
    color: var(--label);
    font-weight: 600;
  }
  .assignee,
  .by span {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .assignee {
    font: var(--type-caption1);
    color: var(--label-secondary);
  }
  .by {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 12px;
    font: var(--type-caption2);
    color: var(--label-secondary);
  }
</style>
