<!-- @page ServicesPage — the whole app: the filters, the services of the one that is shown and the one that is looked at, in three columns (one or two in a narrow window); the form that registers a new one, the question before one is removed, and why there is no service manager to show; driven by one window's Services state -->
<script lang="ts">
  import { tick } from 'svelte'
  type Restart = VosApp.Services.Restart
  type Service = VosApp.Services.Service
  import FilterSidebar from '../organisms/FilterSidebar.svelte'
  import RegisterForm from '../organisms/RegisterForm.svelte'
  import ServiceDetail from '../organisms/ServiceDetail.svelte'
  import ServiceList from '../organisms/ServiceList.svelte'
  import type { Control, Services } from '../lib/services.svelte'
  import { FILTERS, counts, isUp } from '../lib/format'

  interface Props {
    /** This window's state; the composition root builds it with the real backend and host, a story with a fake. */
    services: Services
    /** How often the services are asked of the operating system again, in milliseconds: another program changes them. */
    every?: number
  }

  let { services, every = 5000 }: Props = $props()

  // in a window too narrow for every column, the split view shows one: the kit says when, the same for every app
  let narrow = $state(false)
  // the column in front while narrow, when no service or form is: the filters or the list
  let browsing = $state<'sidebar' | 'content'>('content')
  const selected = $derived(services.selected)
  const title = $derived(FILTERS.find((f) => f.id === services.filter)?.label ?? 'Services')
  const unavailable = $derived(services.loaded && !services.manager.available)
  const showing = $derived(services.registering || selected !== undefined)
  // a service looked at, or the form, is in front; leaving them brings the list back
  const column = $derived(showing ? 'detail' : browsing)

  $effect(() => {
    void services.load()
    return services.listen()
  })

  let app = $state<HTMLElement>()
  /** Put the focus on the first of these test ids that is there: a view that opens or closes leaves it on the page otherwise. */
  async function focusOn(...ids: string[]): Promise<void> {
    await tick()
    for (const id of ids) {
      const el = [...(app?.querySelectorAll<HTMLElement & { updateComplete?: Promise<unknown>; focusRow?: () => void }>('[data-testid]') ?? [])].find((e) => e.dataset.testid === id)
      if (!el) continue
      await el.updateComplete
      if (el.focusRow) el.focusRow()
      else el.shadowRoot?.querySelector<HTMLElement>('button, input, textarea, select')?.focus()
      return
    }
  }

  // a control is disabled while its change is in flight, and the focus falls to the page: once answered it goes back to the control
  // (the page takes it a frame after the control is disabled, so it is looked at a frame later)
  const lost = async (): Promise<boolean> => {
    await new Promise((resolve) => requestAnimationFrame(() => resolve(null)))
    return document.activeElement === null || document.activeElement === document.body
  }
  async function control(service: Service, action: Control): Promise<void> {
    await services.control(service, action)
    if (!(await lost())) return
    const now = services.all.find((s) => s.label === service.label)
    await focusOn(action === 'restart' ? 'services-detail-restart' : now && isUp(now) ? 'services-detail-stop' : 'services-detail-start')
  }
  async function configure(service: Service, change: { autostart?: boolean; description?: string; restart?: Restart }): Promise<void> {
    await services.configure(service, change)
    if (!(await lost())) return
    await focusOn(change.autostart !== undefined ? 'services-detail-autostart' : change.restart !== undefined ? 'services-detail-restart-policy' : 'services-detail-description')
  }

  // the form closed: the focus goes back to what opened it (the plus), or to the way back when the list is not in view
  let formOpen = false
  $effect(() => {
    const open = services.registering
    if (formOpen && !open) void focusOn(narrow && services.selected ? 'services-detail-back' : 'services-register')
    formOpen = open
  })

  // the form was refused (by the page or by the operating system): the focus goes to the field it is about, or back to Register
  // (it was disabled while the operating system answered, and the focus fell to the page)
  const FIELDS = { label: 'label', program: 'program', args: 'args', description: 'description', workingDirectory: 'directory', environment: 'environment', restartDelay: 'restart-delay' }
  let refusal: unknown = null
  $effect(() => {
    const now = services.registering && services.notice?.label === '' ? services.notice : null
    if (now && now !== refusal) {
      const field = now.field
      void focusOn(...(field ? [`services-form-${FIELDS[field]}`] : []), 'services-form-register')
    }
    refusal = now
  })

  // a service opened or closed in a window that shows one column: the focus goes to the way back, or to the row it came from
  let looked: string | undefined
  $effect(() => {
    const now = services.selected?.label
    const before = looked
    looked = now
    if (!narrow || services.registering) return
    if (now !== undefined && now !== before) void focusOn('services-detail-back')
    else if (now === undefined && before !== undefined) void focusOn(`services-item-${before}`, 'services-register')
  })

  /** Unregister the service the person was asked about; the focus goes to the row beside it, or to the plus. */
  async function unregister(): Promise<void> {
    const rows = services.services
    const at = rows.findIndex((s) => s.label === services.asking?.label)
    const beside = rows[at + 1] ?? rows[at - 1]
    const done = await services.unregister()
    if (done) await focusOn(...(beside ? [`services-item-${beside.label}`] : []), 'services-register')
    else await focusOn('services-detail-remove')
  }

  // the operating system does not tell the app when another program changes a service: it is asked again
  $effect(() => {
    const timer = setInterval(() => void services.load(), every)
    return () => clearInterval(timer)
  })
</script>

<main class="app" bind:this={app} data-testid="services-app">
  {#if !services.loaded}
    <div class="waiting">
      {#if !services.failure}<ui-spinner size="large" label="Asking the service manager" data-testid="services-loading"></ui-spinner>{/if}
    </div>
  {:else if unavailable}
    <div class="waiting">
      <ui-empty-state icon="gear" heading="No Service Manager" message={services.manager.problem} data-testid="services-unavailable"></ui-empty-state>
    </div>
  {:else}
    <ui-split-view {column} oncollapsedchange={(e: CustomEvent<{ collapsed: boolean }>) => (narrow = e.detail.collapsed)}>
      <div slot="sidebar">
        <FilterSidebar
          manager={services.manager}
          counts={counts(services.all)}
          selected={narrow ? undefined : services.filter}
          onselect={(filter) => {
            services.setFilter(filter)
            browsing = 'content'
            // a window that shows one column: the list is in front now, and its way back is where the focus goes
            if (narrow) void focusOn('services-back')
          }}
        />
      </div>
      <div slot="content">
        <ServiceList
          {title}
          services={services.services}
          selected={narrow || services.registering ? undefined : selected?.label}
          query={services.query}
          filtered={services.all.length > 0}
          busy={(service) => services.busy(service)}
          back={narrow}
          canRegister={services.manager.installOptions.length > 0}
          onopen={(service) => services.select(service)}
          onquery={(query) => services.setQuery(query)}
          onregister={() => services.openForm()}
          onback={() => {
            browsing = 'sidebar'
            void focusOn(`services-filter-${services.filter}`)
          }}
        />
      </div>
      <div>
        {#if services.registering}
          <RegisterForm
            draft={services.draft}
            manager={services.manager}
            ready={services.ready}
            busy={services.adding}
            notice={services.notice?.label === '' ? services.notice : null}
            ondraft={(change) => services.edit(change)}
            onregister={() => void services.register()}
            oncancel={() => services.cancelForm()}
          />
        {:else if selected}
          <!-- what was typed of one service is not another's: a new detail for each -->
          {#key selected.label}
          <ServiceDetail
            service={selected}
            manager={services.manager}
            busy={services.busy(selected)}
            notice={services.notice?.label === selected.label ? services.notice : null}
            back={narrow}
            backLabel={title}
            oncontrol={(action) => void control(selected, action)}
            onconfigure={(change) => void configure(selected, change)}
            onremove={() => services.ask(selected)}
            onback={() => services.select(null)}
          />
          {/key}
        {:else}
          <div class="waiting">
            <ui-empty-state icon="gear" heading="No Service Selected" message="Choose a service to see how it is doing and to change it." data-testid="services-nothing"></ui-empty-state>
          </div>
        {/if}
      </div>
    </ui-split-view>
  {/if}
  {#if services.asking}
    <ui-alert
      open
      destructive
      action-label="Unregister"
      heading="Unregister “{services.asking.label}”?"
      message="The service is removed from the service manager and stops starting. The program it ran is kept."
      data-testid="services-confirm"
      onconfirm={() => void unregister()}
      oncancel={() => services.keep()}
    ></ui-alert>
  {/if}
  {#if services.registering}
    <!-- the form's own question: with something typed, Cancel and Escape ask first (the kit puts the focus back on Cancel) -->
    <ui-action-sheet
      open={services.leaving}
      anchor="services-cancel"
      heading="You have unsaved changes."
      options={[
        { value: 'discard', label: 'Discard Changes', destructive: true },
        { value: 'keep', label: 'Keep Editing' }
      ]}
      onchoose={(e: CustomEvent<{ value: string }>) => (e.detail.value === 'discard' ? services.closeForm() : (services.leaving = false))}
      oncancel={() => (services.leaving = false)}
      data-testid="services-discard"
    ></ui-action-sheet>
  {/if}
  <!-- why the last call failed to get through (the host's sentence), whatever is in front; what the operating system answered is said at the service or the form -->
  {#if services.failure}
    <ui-banner tone="error" data-testid="services-failure">{services.failure}</ui-banner>
  {/if}
</main>

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--bg);
    color: var(--label);
    font: var(--type-body);
  }
  ui-split-view {
    flex: 1;
  }
  .waiting {
    flex: 1;
    height: 100%;
    display: grid;
    place-items: center;
    padding: 16px;
  }
</style>
