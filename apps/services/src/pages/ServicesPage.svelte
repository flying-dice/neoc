<!-- @page ServicesPage — the whole app: Filters, services and service side by side when wide (the filters behind a button at 700–899 points, a stack below 700), the New Service sheet on top, and the question before a service is unregistered; driven by one window's Services state -->
<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { f7, f7ready, Panel, View, Views } from 'framework7-svelte'
  import FiltersColumn from '../organisms/FiltersColumn.svelte'
  import RegisterSheet from '../organisms/RegisterSheet.svelte'
  import ServiceDetailColumn from '../organisms/ServiceDetailColumn.svelte'
  import ServiceListColumn from '../organisms/ServiceListColumn.svelte'
  import { escapeHtml, pressWithSpace } from '../lib/a11y'
  import { drive } from '../lib/modals'
  import { manageModalFocus, type ModalEvents, type ModalFocus } from '../lib/focus'
  import type { Services } from '../lib/services.svelte'

  interface Props {
    /** This window's state; the composition root builds it with the real `rpc` and `events`. */
    services: Services
  }

  let { services }: Props = $props()

  /** Three columns from here up (decision 005). */
  const WIDE = 900
  /** One column below here. */
  const REGULAR = 700

  let width = $state(typeof window === 'undefined' ? 980 : window.innerWidth)
  const compact = $derived(width < REGULAR)
  const medium = $derived(width >= REGULAR && width < WIDE)
  let filtersShown = $state(false)
  let sidebar = $state<Panel | undefined>()
  $effect(() => {
    if (medium) drive(sidebar, filtersShown)
  })
  let modals: ModalFocus | undefined

  // once, as the window opens (untracked: the state a load reads must not start another)
  $effect(() =>
    untrack(() => {
      void services.load()
      return services.listen()
    })
  )

  // the filters overlay belongs to the in-between width only
  $effect(() => {
    if (!medium) filtersShown = false
  })

  /** Where focus goes when what opened a modal is gone: the open service's More, else Register. */
  const fallback = (): HTMLElement | null =>
    document.querySelector<HTMLElement>('[data-testid="services-register"]:not(.disabled)') ?? document.querySelector<HTMLElement>('[data-testid="services-list-back"]')
  f7ready(() => {
    modals = manageModalFocus(f7 as unknown as ModalEvents, document, fallback)
  })
  $effect(() => {
    const space = pressWithSpace(document.body)
    return () => {
      space.destroy()
      modals?.stop()
    }
  })

  // Framework7 centres an iOS bar's title by measuring it: measure again when a title, a column or the width changes
  $effect(() => {
    void [services.title, services.service?.label, services.column, width, services.phase]
    void tick().then(() => {
      if (!f7) return
      for (const navbar of document.querySelectorAll('.services-app .navbar')) f7.navbar.size(navbar as HTMLElement)
    })
  })

  // the question before a service is unregistered: an alert, Cancel leading, Unregister trailing and red
  $effect(() => {
    const asking = services.asking
    if (!asking || !f7) return
    const dialog = f7.dialog.create({
      title: `Unregister “${escapeHtml(asking.label)}”?`,
      text: 'The service is removed from the service manager and stops starting. The program it ran is kept.',
      cssClass: 'services-confirm',
      destroyOnClose: true,
      buttons: [
        { text: 'Cancel', cssClass: 'services-confirm-cancel' },
        { text: 'Unregister', color: 'red', cssClass: 'services-confirm-unregister', onClick: () => void services.unregister() }
      ],
      on: {
        closed: () => {
          if (services.asking?.label === asking.label) services.keep()
        }
      }
    })
    dialog.el.dataset.testid = 'services-confirm'
    dialog.el.querySelector('.services-confirm-cancel')?.setAttribute('data-testid', 'services-confirm-cancel')
    dialog.el.querySelector('.services-confirm-unregister')?.setAttribute('data-testid', 'services-confirm-unregister')
    dialog.open()
    return () => {
      if (dialog.opened) dialog.close()
    }
  })

  /** The keyboard: Escape answers the modal on top (Keep Editing in the discard question), ⌘N opens New Service. */
  function onkeydown(event: KeyboardEvent): void {
    const top = modals?.top() ?? null
    if (event.key === 'Escape') {
      if (top?.type === 'dialog') {
        event.preventDefault()
        f7.dialog.close()
      } else if (top?.el.classList.contains('services-sheet') && !services.discarding) {
        event.preventDefault()
        services.cancelRegister()
      } else if (!top && filtersShown) filtersShown = false
      return
    }
    if (!(event.metaKey || event.ctrlKey) || event.altKey) return
    if (event.key.toLowerCase() === 'n' && !top && services.canRegister) {
      event.preventDefault()
      services.openRegister()
    }
  }
</script>

<svelte:window bind:innerWidth={width} {onkeydown} />

{#if !compact}
  <Panel
    left
    cover
    visibleBreakpoint={WIDE}
    bind:this={sidebar}
    onPanelClosed={() => (filtersShown = false)}
    class="services-sidebar {medium ? 'overlay' : ''}"
    data-testid="services-sidebar"
  >
    <View>
      <FiltersColumn {services} compact={false} onchoose={() => (filtersShown = false)} />
    </View>
  </Panel>
{/if}

<Views class="services-columns {compact ? 'compact' : 'regular'} {medium ? 'medium' : ''} show-{services.column}" data-testid="services-app">
  {#if compact}
    <View class="services-col services-col-filters">
      <FiltersColumn {services} compact onchoose={() => {}} />
    </View>
  {/if}
  <View class="services-col services-col-list">
    <ServiceListColumn {services} {compact} sidebarButton={medium} onshowfilters={() => (filtersShown = true)} />
  </View>
  <View class="services-col services-col-detail">
    <ServiceDetailColumn {services} {compact} />
  </View>
</Views>

<RegisterSheet {services} {compact} />

<style>
  :global(.services-app .services-columns) {
    display: flex;
  }
  :global(.services-app .services-col) {
    flex: 1 1 0;
    min-width: 0;
  }
  /* the content column: min(340, max(280, w × 0.34)) */
  :global(.services-app .services-columns.regular .services-col-list) {
    flex: 0 0 clamp(280px, 34vw, 340px);
    border-right: 0.5px solid var(--f7-list-item-border-color);
  }
  :global(.services-app .services-columns.compact .services-col) {
    display: none;
  }
  :global(.services-app .services-columns.compact.show-filters .services-col-filters),
  :global(.services-app .services-columns.compact.show-list .services-col-list),
  :global(.services-app .services-columns.compact.show-detail .services-col-detail) {
    display: block;
  }
  /* the sidebar: min(280, max(200, w × 0.286)); 280 when it opens over the list */
  :global(.services-app .services-sidebar) {
    --f7-panel-left-width: clamp(200px, 28.6vw, 280px);
    border-right: 0.5px solid var(--f7-list-item-border-color);
  }
  :global(.services-app .services-sidebar.overlay) {
    --f7-panel-left-width: 280px;
  }
  /*
   * Framework7's switch, kept as it is drawn (system green, no outline: its off track is one plain grey), with its
   * checkbox reachable from the keyboard: Framework7 hides it, which leaves the switch out of the tab order.
   */
  :global(.services-app) {
    --f7-toggle-inactive-border-color: #e4e4e6;
    --f7-toggle-inactive-bg-color: #e4e4e6;
  }
  :global(html.dark .services-app) {
    --f7-toggle-inactive-border-color: #47474c;
    --f7-toggle-inactive-bg-color: #47474c;
  }
  :global(.services-app .toggle input[type='checkbox']) {
    display: block;
    position: absolute;
    inset: 0;
    z-index: 3;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }
  :global(.services-app .toggle input[type='checkbox']:focus-visible + .toggle-icon) {
    outline: 2px solid var(--f7-theme-color);
    outline-offset: 2px;
  }
</style>
