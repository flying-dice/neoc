<!-- @molecule IssueCard — one issue on the board, as a row of its column's list: its title over its key, the kind of work it is and, when it is not the usual one, its priority, then who it is assigned to, who reported it and who changed it last; a tap opens it, it can be dragged to another column, and the button at the end of the row moves it one column on -->
<script lang="ts">
  type Issue = VosApp.Projects.Issue
  import { priorityOf, typeOf } from '../lib/catalog'
  import type { Who } from '@vos/kit/members'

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
  // the priority is said in words, in the label colour, and only when it is not the usual one
  const about = $derived([issue.key, type.label, ...(issue.priority === 'medium' ? [] : [priorityOf(issue.priority).label])].join(' · '))
</script>

<!-- dragging is a shortcut for a pointer: the button on the row and the status in the issue do the same for everyone;
     ui-row is a row (its own role and keys), which Svelte cannot see inside -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<ui-row
  tappable
  heading={issue.title}
  subheading={about}
  icon={type.icon}
  icon-color={type.color}
  draggable="true"
  onpress={onopen}
  ondragstart={(e: DragEvent) => {
    e.dataTransfer?.setData('text/plain', issue.key)
    ondrag(true)
  }}
  ondragend={() => ondrag(false)}
  data-testid={id}
>
  <!-- the row's own text, its title over what it is, and under them who it is assigned to and who reported and changed
       it; the row is still named by its heading and subheading -->
  <span class="text">
    <span class="title">{issue.title}</span>
    <span class="subtitle">{about}</span>
    {#if assignee}
      <span class="assignee" data-testid="{id}-assignee">Assigned to <ui-member name={assignee.name} avatar={assignee.avatar} agent={assignee.agent} state={assignee.state} size={16}></ui-member></span>
    {/if}
    {#if reporter || changedBy}
      <span class="by">
        {#if reporter}<span data-testid="{id}-reporter">Reported by <ui-member name={reporter.name} avatar={reporter.avatar} agent={reporter.agent} state={reporter.state} size={16}></ui-member></span>{/if}
        {#if changedBy}<span data-testid="{id}-changed-by">Changed by <ui-member name={changedBy.name} avatar={changedBy.avatar} agent={changedBy.agent} state={changedBy.state} size={16}></ui-member></span>{/if}
      </span>
    {/if}
  </span>
  {#if next}
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button slot="trailing" variant="plain" size="small" square hit label="Move {issue.key} to {next}" title="Move {issue.key} to {next}" onclick={onadvance} data-testid="{id}-advance">
      <ui-icon slot="icon" name="chevron.right"></ui-icon>
    </ui-button>
  {/if}
</ui-row>

<style>
  /* the row's own two lines, as the kit draws them, then who it is about in smaller type. A tap on them is the row's:
     what a row holds in its slot sits over the row's own press, and would take the tap */
  .text {
    pointer-events: none;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .title,
  .subtitle {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .subtitle {
    font: var(--type-subheadline);
    letter-spacing: var(--tracking-subheadline);
    color: var(--label-secondary);
  }
  .assignee,
  .by span {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .assignee,
  .by {
    margin-top: 3px;
    font: var(--type-caption1);
    color: var(--label-secondary);
  }
  .by {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 12px;
  }
</style>
