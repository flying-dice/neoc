<!-- @molecule MentionList — who can be mentioned, as a list over the composer while a name is typed after @: the channel's people, its agents, then the other people under Not in This Channel; the composer's arrow keys move the mark, which its Enter picks, and a row can be pressed -->
<script lang="ts">
  import type { Who } from '@vos/kit/members'
  import type { MentionGroup } from '../lib/mentions'

  interface Props {
    groups: readonly MentionGroup[]
    /** The marked option, counted through every group. */
    marked: number
    /** The list's id: the composer's field points at it, and at the marked option (`<id>-<n>`). */
    id: string
    onpick: (who: Who) => void
  }

  let { groups, marked, id, onpick }: Props = $props()

  // where each group's first option is, counted through every group
  const starts = $derived(groups.reduce<number[]>((acc, _, i) => [...acc, i === 0 ? 0 : (acc[i - 1] ?? 0) + (groups[i - 1]?.options.length ?? 0)], []))
</script>

<!-- the kit's list of options: the marked one is the selected row; a press keeps the focus in the field (mousedown); an
     agent's row is named with what its value says -->
<div class="card" data-testid="teams-mentions">
  <ui-list {id} variant="sidebar" selection="single" label="Mention someone">
    {#each groups as group, g (group.label)}
      <ui-section header={group.label}>
        {#each group.options as who, i (who.id)}
          {@const n = (starts[g] ?? 0) + i}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <ui-row
            id="{id}-{n}"
            heading={who.name}
            value={who.agent ? 'Agent' : undefined}
            label={who.agent ? `${who.name}, Agent` : undefined}
            selected={n === marked}
            onmousedown={(e: MouseEvent) => e.preventDefault()}
            onpress={() => onpick(who)}
            data-testid="teams-mention-{who.id}"
            ><ui-avatar slot="leading" name={who.name} avatar={who.avatar} agent={who.agent} size={24} aria-hidden="true"></ui-avatar></ui-row
          >
        {/each}
      </ui-section>
    {/each}
  </ui-list>
</div>

<style>
  /* it floats over the channel, on the material of what floats */
  .card {
    box-sizing: border-box;
    max-height: 280px;
    overflow-y: auto;
    padding: 8px 0 0;
    border-radius: var(--radius-lg);
    background: var(--material-thick);
    backdrop-filter: var(--material-blur);
    box-shadow: var(--shadow-popover);
  }
</style>
