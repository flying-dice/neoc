<!-- @molecule IssueCard — one issue on the board, as a card of its column: its title, which opens it, over its key, the kind of work it is and, when it is not the usual one, its priority; it can be dragged to another column, and the button at its foot moves it one column on -->
<script lang="ts">
  import { Card, CardFooter, CardHeader, Icon, Link } from 'framework7-svelte'
  type Issue = VosApp.Projects.Issue
  import { priorityOf, typeOf } from '../lib/catalog'
  import { colorOf, iconOf } from '../lib/framework7'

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
  // the priority is said in words, and only when it is not the usual one
  const about = $derived([issue.key, type.label, ...(issue.priority === 'medium' ? [] : [priorityOf(issue.priority).label])].join(' · '))
</script>

<!-- dragging is a shortcut for a pointer: the button at the foot and the status in the issue do the same for everyone -->
<Card
  class="issue-card"
  draggable="true"
  ondragstart={(e: DragEvent) => {
    e.dataTransfer?.setData('text/plain', issue.key)
    ondrag(true)
  }}
  ondragend={() => ondrag(false)}
>
  <CardHeader>
    <Link class="issue-title" onclick={onopen} data-testid={id}>{issue.title}</Link>
  </CardHeader>
  <CardFooter>
    <span class="about">
      <Icon f7={iconOf(type.icon)} size={16} color={colorOf(type.color)} aria-hidden="true" />
      <span data-testid="{id}-about">{about}</span>
    </span>
    {#if next}
      <Link aria-label="Move {issue.key} to {next}" title="Move {issue.key} to {next}" onclick={onadvance} data-testid="{id}-advance">
        <Icon f7="chevron_right" size={20} aria-hidden="true" />
      </Link>
    {/if}
  </CardFooter>
</Card>

<style>
  :global(.issue-card) {
    margin: 0 0 10px;
    cursor: grab;
  }
  :global(.issue-card .card-header) {
    min-height: 0;
    padding-block: 10px 4px;
  }
  /* the title reads as the card's own, not as a link in the text */
  :global(.issue-card .issue-title) {
    display: block;
    width: 100%;
    color: var(--f7-text-color);
    font-size: 15px;
    font-weight: 600;
    line-height: 1.3;
    overflow-wrap: anywhere;
  }
  :global(.issue-card .card-footer) {
    min-height: 36px;
    padding-block: 2px;
  }
  .about {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
</style>
