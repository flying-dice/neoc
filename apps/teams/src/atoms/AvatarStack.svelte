<!-- @atom AvatarStack — a channel's people as a stack of their avatars, the first few overlapping, and how many there are in all -->
<script lang="ts">
  import type { Who } from '../lib/members'

  interface Props {
    people: readonly Who[]
    /** How many avatars are drawn; the count says the rest. */
    most?: number
  }

  let { people, most = 3 }: Props = $props()

  const shown = $derived(people.slice(0, most))
</script>

<!-- the button around it is named with the count: the pictures say nothing more to a screen reader -->
<span class="stack" aria-hidden="true">
  <span class="avatars">
    {#each shown as person (person.id)}
      <ui-avatar name={person.name} avatar={person.avatar} size={22}></ui-avatar>
    {/each}
  </span>
  <span class="count">{people.length}</span>
</span>

<style>
  .stack {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .avatars {
    display: inline-flex;
  }
  /* each avatar overlaps the one before it, ringed in the bar's colour so the two read apart */
  .avatars ui-avatar {
    border-radius: 50%;
    box-shadow: 0 0 0 2px var(--bg);
  }
  .avatars ui-avatar + ui-avatar {
    margin-inline-start: -6px;
  }
  .count {
    font: var(--type-subheadline);
    color: var(--label-secondary);
    font-variant-numeric: tabular-nums;
  }
</style>
