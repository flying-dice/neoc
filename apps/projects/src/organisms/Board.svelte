<!-- @organism Board — a project's issues in the three columns of its board, the most pressing first, with the field the next one is typed in; an issue is moved by dragging its card to another column, or with the button on the card -->
<script lang="ts">
  import { Badge, Block, BlockTitle } from 'framework7-svelte'
  import { tick } from 'svelte'
  type Issue = VosApp.Projects.Issue
  type Status = VosApp.Projects.Status
  import Composer from '../molecules/Composer.svelte'
  import IssueCard from '../molecules/IssueCard.svelte'
  import { STATUSES } from '../lib/catalog'
  import { focusOn } from '../lib/framework7'

  interface Props {
    /** The issues of each column, in the order they are shown. */
    columns: Readonly<Record<Status, readonly Issue[]>>
    /** What is typed as the next issue. */
    draft: string
    onopen: (issue: Issue) => void
    onmove: (issue: Issue, status: Status) => void
    ondraft: (text: string) => void
    onadd: () => void
  }

  let { columns, draft, onopen, onmove, ondraft, onadd }: Props = $props()

  // the card that is being dragged, and the column it is over
  let dragged = $state<Issue | null>(null)
  let over = $state<Status | null>(null)

  // an issue moved on with its button is drawn in another column: the focus goes with it, never to the page
  let section = $state<HTMLElement>()
  let follow: string | null = null
  $effect(() => {
    void columns
    const key = follow
    if (key === null) return
    void tick().then(() => {
      if (document.activeElement && document.activeElement !== document.body) return
      const advance = `projects-card-${key}-advance`
      focusOn(section, section?.querySelector(`[data-testid="${advance}"]`) ? advance : `projects-card-${key}`)
      follow = null
    })
  })

  function drop(status: Status): void {
    const issue = dragged
    dragged = null
    over = null
    if (issue && issue.status !== status) onmove(issue, status)
  }
</script>

<section class="board" bind:this={section} aria-label="Board" data-testid="projects-board">
  <Composer {draft} label="New Issue" action="Add the issue" testid="projects-new-issue" {ondraft} {onadd} />
  <div class="columns">
    {#each STATUSES as status, at (status.value)}
      {@const issues = columns[status.value]}
      <!-- a column takes a dragged card; the same move is the button on the card, for a keyboard and a finger -->
      <section
        class="column"
        class:over={over === status.value && dragged?.status !== status.value}
        aria-label={status.label}
        ondragover={(e) => {
          if (!dragged) return
          e.preventDefault()
          over = status.value
        }}
        ondragleave={() => {
          if (over === status.value) over = null
        }}
        ondrop={(e) => {
          e.preventDefault()
          drop(status.value)
        }}
        data-testid="projects-column-{status.value}"
      >
        <BlockTitle>
          {status.label}
          <Badge data-testid="projects-column-{status.value}-count">{issues.length}</Badge>
        </BlockTitle>
        {#if issues.length > 0}
          <div data-testid="projects-column-{status.value}-cards">
            {#each issues as issue (issue.id)}
              <IssueCard
                {issue}
                next={STATUSES[at + 1]?.label}
                onopen={() => onopen(issue)}
                onadvance={() => {
                  const next = STATUSES[at + 1]
                  follow = issue.key
                  if (next) onmove(issue, next.value)
                }}
                ondrag={(dragging) => {
                  dragged = dragging ? issue : null
                  if (!dragging) over = null
                }}
              />
            {/each}
          </div>
        {:else}
          <Block data-testid="projects-column-{status.value}-empty">No Issues</Block>
        {/if}
      </section>
    {/each}
  </div>
</section>

<style>
  /* the board's three columns: Framework7 has no board, so the columns are laid out here, and nothing else is styled */
  .board {
    container-type: inline-size;
  }
  .columns {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    align-items: start;
  }
  .column {
    min-width: 0;
    min-height: 120px;
  }
  /* where a dragged card would land */
  .column.over {
    outline: 2px solid var(--f7-theme-color);
  }
  @container (max-width: 560px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
