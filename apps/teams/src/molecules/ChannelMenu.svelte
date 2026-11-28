<!-- @molecule ChannelMenu — the channel's menu, from the button at the end of its header: Rename, Add agent, and Archive or Unarchive; the arrow keys move through it, Escape closes it -->
<script lang="ts">
  interface Props {
    archived: boolean
    onrename: () => void
    onaddagent: () => void
    onarchive: (archived: boolean) => void
  }

  let { archived, onrename, onaddagent, onarchive }: Props = $props()

  let open = $state(false)
  let menu = $state<HTMLElement>()
  let button = $state<HTMLButtonElement>()

  const items = (): HTMLElement[] => [...(menu?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])]

  $effect(() => {
    if (!open) return
    items()[0]?.focus()
    // a press anywhere else closes it
    const away = (event: PointerEvent): void => {
      const target = event.target as Node | null
      if (target && !menu?.contains(target) && !button?.contains(target)) open = false
    }
    document.addEventListener('pointerdown', away, true)
    return () => document.removeEventListener('pointerdown', away, true)
  })

  function close(): void {
    open = false
    button?.focus()
  }

  function choose(action: () => void): void {
    close()
    action()
  }

  function keyed(event: KeyboardEvent): void {
    const all = items()
    const at = all.indexOf(document.activeElement as HTMLElement)
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      const next = (at + (event.key === 'ArrowDown' ? 1 : all.length - 1)) % all.length
      all[next]?.focus()
    } else if (event.key === 'Home' || event.key === 'End') {
      event.preventDefault()
      all[event.key === 'Home' ? 0 : all.length - 1]?.focus()
    } else if (event.key === 'Escape') {
      event.preventDefault()
      close()
    } else if (event.key === 'Tab') {
      open = false
    }
  }
</script>

<div class="anchor">
  <button
    bind:this={button}
    type="button"
    class="trigger"
    aria-label="Channel menu"
    aria-haspopup="menu"
    aria-expanded={open}
    onclick={() => (open = !open)}
    data-testid="teams-menu"
  >
    <ui-icon name="ellipsis" size={20}></ui-icon>
  </button>
  {#if open}
    <!-- the menu's keys move the focus between its items, which are buttons -->
    <div class="menu" role="menu" tabindex="-1" aria-label="Channel" bind:this={menu} onkeydown={keyed}>
      <button type="button" role="menuitem" tabindex="-1" onclick={() => choose(onrename)} data-testid="teams-menu-rename">Rename…</button>
      <button type="button" role="menuitem" tabindex="-1" onclick={() => choose(onaddagent)} data-testid="teams-menu-add-agent">Add Agent…</button>
      <button type="button" role="menuitem" tabindex="-1" onclick={() => choose(() => onarchive(!archived))} data-testid="teams-menu-archive">
        {archived ? 'Unarchive' : 'Archive'}
      </button>
    </div>
  {/if}
</div>

<style>
  .anchor {
    position: relative;
  }
  /* drawn as the kit's plain square button: the glyph in the accent, a 44 pt target */
  .trigger {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-md);
    background: none;
    color: var(--link);
    cursor: pointer;
  }
  .trigger:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -4px;
  }
  .menu {
    position: absolute;
    top: 100%;
    right: 0;
    z-index: 10;
    display: flex;
    flex-direction: column;
    min-width: 200px;
    padding: 6px;
    border-radius: var(--radius-lg);
    background: var(--bg-elevated);
    box-shadow: var(--shadow-popover);
    outline: none;
  }
  .menu button {
    min-height: 44px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--radius-md);
    background: none;
    color: var(--label);
    font: var(--type-body);
    text-align: start;
    cursor: pointer;
  }
  .menu button:hover,
  .menu button:focus-visible {
    background: var(--fill-secondary);
    outline: none;
  }
</style>
