<!-- @organism IssueList — every issue of a project in the order they were added, each with its key, the kind of work it is, its priority and the column it is in, and the field the next one is typed in; a tap opens an issue -->
<script lang="ts">
  import { Block, Icon, List, ListItem } from 'framework7-svelte'
  type Issue = VosApp.Projects.Issue
  import Composer from '../molecules/Composer.svelte'
  import { priorityOf, statusOf, typeOf } from '../lib/catalog'
  import { colorOf, iconOf } from '../lib/framework7'

  interface Props {
    issues: readonly Issue[]
    /** What is typed as the next issue. */
    draft: string
    onopen: (issue: Issue) => void
    ondraft: (text: string) => void
    onadd: () => void
  }

  let { issues, draft, onopen, ondraft, onadd }: Props = $props()
</script>

<section class="issues" aria-label="Issues">
  <Composer {draft} label="New Issue" action="Add the issue" testid="projects-new-issue" {ondraft} {onadd} />
  {#if issues.length > 0}
    <List inset strong dividers data-testid="projects-issues">
      {#each issues as issue (issue.id)}
        {@const type = typeOf(issue.type)}
        <ListItem
          link="#"
          title={issue.title}
          footer="{issue.key} · {type.label} · {priorityOf(issue.priority).label}"
          after={statusOf(issue.status).label}
          onclick={() => onopen(issue)}
          data-testid="projects-issue-row-{issue.key}"
        >
          {#snippet media()}
            <Icon f7={iconOf(type.icon)} size={22} color={colorOf(type.color)} aria-hidden="true" />
          {/snippet}
        </ListItem>
      {/each}
    </List>
  {:else}
    <Block class="empty" data-testid="projects-issues-empty">
      <p class="heading">No Issues</p>
      <p>Type one above.</p>
    </Block>
  {/if}
</section>

<style>
  .issues :global(.empty) {
    text-align: center;
    color: var(--f7-block-footer-text-color);
  }
  .issues :global(.empty .heading) {
    margin-bottom: 4px;
    font-size: 20px;
    font-weight: 600;
    color: var(--f7-text-color);
  }
</style>
