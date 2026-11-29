<!-- @molecule IssueCard — one issue on the board, as a row of its column's list: its title over its key, the kind of work it is and, when it is not the usual one, its priority; a tap opens it, it can be dragged to another column, and the button at the end of the row moves it one column on -->
<script lang="ts">
  type Issue = VosApp.Projects.Issue
  import { priorityOf, typeOf } from '../lib/catalog'

  interface Props {
    issue: Issue
    /** The name of the column after the one it is in; left out in the last column. */
    next?: string
    onopen: () => void
    /** Move it to the next column. */
    onadvance: () => void
    /** It was picked up to be dragged, or put down. */
    ondrag: (dragging: boolean) => void
  }

  let { issue, next, onopen, onadvance, ondrag }: Props = $props()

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
  {#if next}
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button slot="trailing" variant="plain" size="small" square hit label="Move {issue.key} to {next}" title="Move {issue.key} to {next}" onclick={onadvance} data-testid="{id}-advance">
      <ui-icon slot="icon" name="chevron.right"></ui-icon>
    </ui-button>
  {/if}
</ui-row>
