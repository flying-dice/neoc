<!--
  @molecule Avatar — a member of the host as a picture: their own, or else an icon or their initials on a colour
  (`avatarLook` in ../avatar.ts, which the app kit's `ui-avatar` draws the same way). A person is a circle and an agent a
  rounded square, so an agent is never taken for a person. Named by the member's name.
  Atoms: Icon.
-->
<script lang="ts">
  import Icon from '../atoms/Icon.svelte'
  import { avatarLook } from '../avatar'

  interface Props {
    /** The member's name: the initials, the colour behind them, and what a screen reader says. */
    name: string
    /** The wire avatar: an icon name, a colour or a picture's `data:` URL; absent for none. */
    avatar?: string | null
    /** An agent, drawn as a rounded square. */
    agent?: boolean
    /** Pixels across. */
    size?: number
  }

  let { name, avatar, agent = false, size = 32 }: Props = $props()

  const look = $derived(avatarLook(name, avatar))
</script>

{#if look.kind === 'picture'}
  <img
    class="avatar"
    class:agent
    src={look.src}
    alt={name}
    width={size}
    height={size}
    style:--size="{size}px"
  />
{:else}
  <!-- the initials are drawn, not written: the avatar is a picture named by the member's name, with no text of its own
       to be read twice in a row that names the member already -->
  <span
    class="avatar fill"
    class:agent
    role="img"
    aria-label={name}
    data-initials={look.kind === 'initials' ? look.initials : undefined}
    style:--size="{size}px"
    style:--fill={look.fill}
    style:--ink={look.ink}
  >
    {#if look.kind === 'icon'}
      <Icon name={look.icon} size={Math.round(size * 0.55)} weight={2.2} color="var(--ink)" />
    {/if}
  </span>
{/if}

<style>
  .avatar {
    flex: none;
    display: block;
    box-sizing: border-box;
    width: var(--size);
    height: var(--size);
    border-radius: 50%;
    object-fit: cover;
  }
  /* an agent: the rounded square of an app icon */
  .agent {
    border-radius: calc(var(--size) * 0.24);
  }
  .fill {
    display: grid;
    place-items: center;
    background: var(--fill);
    color: var(--ink);
    font-size: calc(var(--size) * 0.4);
    font-weight: 600;
    line-height: 1;
    letter-spacing: 0;
    user-select: none;
  }
  .fill[data-initials]::before {
    content: attr(data-initials);
  }
</style>
