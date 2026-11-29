<!-- @molecule MentionList — who can be mentioned, as a list over the composer while a name is typed after @: the channel's people, its agents, then the other people under Not in this channel; the arrow keys move the mark, which Enter or Tab picks -->
<script lang="ts">
  import type { Who } from '@vos/kit/members'
  import type { MentionGroup } from '../lib/mentions'

  interface Props {
    groups: readonly MentionGroup[]
    /** The marked option, counted through every group. */
    marked: number
    /** The listbox's id: the composer's field points at it, and at the marked option (`<id>-<n>`). */
    id: string
    onpick: (who: Who) => void
  }

  let { groups, marked, id, onpick }: Props = $props()

  // where each group's first option is, counted through every group
  const starts = $derived(groups.reduce<number[]>((acc, _, i) => [...acc, i === 0 ? 0 : (acc[i - 1] ?? 0) + (groups[i - 1]?.options.length ?? 0)], []))
</script>

<div class="list" role="listbox" {id} aria-label="Mention someone" data-testid="teams-mentions">
  {#each groups as group, g (group.label)}
    <div role="group" aria-labelledby="{id}-group-{g}">
      <div class="label" id="{id}-group-{g}">{group.label}</div>
      {#each group.options as who, i (who.id)}
        {@const n = (starts[g] ?? 0) + i}
        <!-- the keys are the field's: an option is pressed, or picked from the field with Enter or Tab; pressing it keeps the field's focus -->
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_interactive_supports_focus -->
        <div
          id="{id}-{n}"
          class="option"
          class:marked={n === marked}
          role="option"
          aria-selected={n === marked}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => onpick(who)}
          data-testid="teams-mention-{who.id}"
        >
          <ui-avatar name={who.name} avatar={who.avatar} agent={who.agent} size={22} aria-hidden="true"></ui-avatar>
          <span class="name">{who.name}</span>
          {#if who.agent}<span class="kind">Agent</span>{/if}
        </div>
      {/each}
    </div>
  {/each}
</div>

<style>
  .list {
    box-sizing: border-box;
    max-height: 260px;
    overflow-y: auto;
    padding: 6px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-lg);
    background: var(--bg-elevated);
    box-shadow: var(--shadow-popover);
  }
  .label {
    padding: 6px 10px 2px;
    font: var(--type-footnote);
    font-weight: 600;
    color: var(--label-secondary);
  }
  .option {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
    padding: 2px 10px;
    border-radius: var(--radius-md);
    font: var(--type-body);
    cursor: pointer;
  }
  .marked {
    background: var(--fill-secondary);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .kind {
    font: var(--type-caption1);
    color: var(--label-secondary);
  }
</style>
