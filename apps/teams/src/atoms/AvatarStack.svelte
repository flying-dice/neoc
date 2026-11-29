<!-- @atom AvatarStack — a channel's people as a stack of their avatars, the first few overlapping, and how many there are in all; then its agents, each a small rounded square -->
<script lang="ts">
  import type { Who } from '@vos/kit/members'

  interface Props {
    people: readonly Who[]
    agents?: readonly Who[]
    /** How many people's avatars are drawn; the count says the rest. */
    most?: number
  }

  let { people, agents = [], most = 3 }: Props = $props()

  const shown = $derived(people.slice(0, most))
</script>

<!-- the count is read; the pictures say nothing more to a screen reader -->
<span class="stack">
  <span class="avatars" aria-hidden="true">
    {#each shown as person (person.id)}
      <ui-avatar name={person.name} avatar={person.avatar} size={22}></ui-avatar>
    {/each}
  </span>
  <span class="count">{people.length}</span>
  {#if agents.length > 0}
    <span class="agents" aria-hidden="true" data-testid="teams-header-agents">
      {#each agents as agent (agent.id)}
        <ui-avatar name={agent.name} avatar={agent.avatar} agent size={22}></ui-avatar>
      {/each}
    </span>
  {/if}
</span>

<style>
  .stack {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .avatars,
  .agents {
    display: inline-flex;
  }
  .agents {
    gap: 4px;
    margin-inline-start: 4px;
  }
  /* each avatar overlaps the one before it by 8px; the one under it is cut away 2px around it, so the two read apart */
  .avatars ui-avatar + ui-avatar {
    margin-inline-start: -8px;
  }
  .avatars ui-avatar:not(:last-child) {
    mask: radial-gradient(circle 13px at 25px 50%, transparent 12.5px, #000 13px);
  }
  .count {
    font: var(--type-subheadline);
    letter-spacing: var(--tracking-subheadline);
    color: var(--label-secondary);
    font-variant-numeric: tabular-nums;
  }
</style>
