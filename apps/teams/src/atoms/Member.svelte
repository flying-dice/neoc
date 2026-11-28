<!-- @atom Member — a person or an agent in a channel: their avatar (an agent's is a rounded square) and their name, which says so when they are no longer active -->
<script lang="ts">
  import { described, type Who } from '../lib/members'

  interface Props {
    who: Who
    /** The avatar's width and height in px. */
    size?: number
  }

  let { who, size = 24 }: Props = $props()

  const said = $derived(described(who))
</script>

<!-- the name is the text: the avatar beside it says nothing more to a screen reader, which is told an agent is one -->
<span class="member" title={said}>
  <ui-avatar name={who.name} avatar={who.avatar} agent={who.agent} {size} aria-hidden="true"></ui-avatar>
  <span class="name"
    >{who.name}{#if who.agent}<span class="unseen">, an agent</span>{/if}{#if who.state === 'deactivated'}{' '}(no longer active){/if}</span
  >
</span>

<style>
  .member {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    max-width: 100%;
    vertical-align: middle;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* read, not shown: the avatar's shape shows it */
  .unseen {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
