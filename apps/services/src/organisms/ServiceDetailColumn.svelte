<!-- @organism ServiceDetailColumn — the open service: its tile, name and state, Start or Stop, Restart and Unregister, a banner when the last change did not work, Settings (Start Automatically, Restart, Description edited in place) and the read-only Definition; More repeats Restart and Unregister -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import StateTile from '../atoms/StateTile.svelte'
  import StateWord from '../atoms/StateWord.svelte'
  import { BlockFooter, BlockTitle, Link, List, ListItem, NavLeft, NavRight, NavTitle, Navbar, Page, Popover, Preloader } from 'framework7-svelte'
  import ActionBar from '../molecules/ActionBar.svelte'
  import ErrorBanner from '../molecules/ErrorBanner.svelte'
  import StateMessage from '../molecules/StateMessage.svelte'
  import { drive } from '../lib/modals'
  import { breakable, glyphOf, isUp, middleCut, RESTARTS, restartLabel, toneOf, unsaid } from '../lib/format'
  import type { Services } from '../lib/services.svelte'

  type Service = VosApp.Services.Service

  interface Props {
    services: Services
    /** One column at a time: a back button to the list. */
    compact: boolean
  }

  let { services, compact }: Props = $props()

  let menuOpen = $state(false)
  let menu = $state<Popover | undefined>()
  $effect(() => drive(menu, menuOpen, '.services-more'))
  let restartOpen = $state(false)
  let restartMenu = $state<Popover | undefined>()
  $effect(() => drive(restartMenu, restartOpen, '.services-restart-value'))

  const service = $derived(services.service)
  const busy = $derived(service ? services.busy(service.label) : false)
  const banner = $derived(service ? services.bannerOf(service.label) : undefined)
  const manager = $derived(services.manager)

  // a menu of a service that is gone or busy closes
  $effect(() => {
    if (!service || busy) {
      menuOpen = false
      restartOpen = false
    }
  })

  let width = $state(typeof window === 'undefined' ? 980 : window.innerWidth)
  /** The back button names where it goes, unless that would squeeze the title: then it is just Back (NAV-09). */
  const backLabel = $derived.by(() => {
    const to = services.title
    const items = (n: number): number => n * 9.5 + 8
    const space = width - (32 + items(to.length + 1) + 44 + 8)
    return space < Math.min(service?.label.length ?? 0, 22) * 9.5 ? 'Back' : to
  })

  /** Close the menu, then do what its item says. */
  const fromMenu = (act: () => void) => (): void => {
    menuOpen = false
    restartOpen = false
    act()
  }

  /** The switch shows what the service has once the answer is in, whatever it ended in. */
  async function setAutostart(target: HTMLInputElement, s: Service): Promise<void> {
    await services.configure(s.label, { autostart: target.checked })
    target.checked = services.service?.autostart === true
  }

  const descriptionShown = $derived(service ? (services.descDraft ?? service.description ?? '') : '')
  const editable = (option: string): boolean => !busy && services.changes(option)

  function onDescriptionKey(event: KeyboardEvent): void {
    if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
      event.preventDefault()
      void services.commitDescription()
    } else if (event.key === 'Escape') {
      event.preventDefault()
      event.stopPropagation()
      services.revertDescription()
      ;(event.currentTarget as HTMLTextAreaElement).value = service?.description ?? ''
    }
  }

  const footer = $derived(
    services.descError ??
      (services.readOnly ? 'This service manager does not change these settings.' : services.descDraft !== null ? 'Return saves the description. Escape puts it back.' : null)
  )

  /** A definition row's value, or how its absence is said. */
  function definition(s: Service): { key: string; value: string; mono: boolean; testid: string }[] {
    const said = (field: string, value: string | undefined, mono = true): { value: string; mono: boolean } => {
      const absent = unsaid(manager, field, value !== undefined && value !== '')
      return absent ? { value: absent, mono: false } : { value: value ?? '', mono }
    }
    const args = s.args ?? []
    const environment = s.environment ?? []
    const delay = s.restartDelaySecs
    return [
      { key: 'Program', ...(s.program ?? s.commandLine ? { value: s.program ?? s.commandLine ?? '', mono: true } : { value: 'Not Available', mono: false }), testid: 'program' },
      { key: 'Arguments', ...(manager.reported.includes('args') ? (args.length === 0 ? { value: 'None', mono: false } : { value: args.join('\n'), mono: true }) : { value: 'Not Supported', mono: false }), testid: 'args' },
      { key: 'Working Directory', ...said('working_directory', s.workingDirectory), testid: 'working-directory' },
      {
        key: 'Environment',
        ...(manager.reported.includes('environment')
          ? environment.length === 0
            ? { value: 'None', mono: false }
            : { value: environment.map((v) => `${v.name}=${v.value}`).join('\n'), mono: true }
          : { value: 'Not Supported', mono: false }),
        testid: 'environment'
      },
      { key: 'Restart Delay', ...said('restart_delay_secs', delay === undefined ? undefined : `${delay} second${delay === 1 ? '' : 's'}`, false), testid: 'restart-delay' },
      { key: 'Runs As', ...said('user', s.user, false), testid: 'user' },
      { key: 'Defined In', ...said('path', s.path), testid: 'path' }
    ]
  }
</script>

<svelte:window bind:innerWidth={width} />

<Page name="service" data-testid="services-detail">
  <Navbar outline={false}>
    <NavLeft>
      {#if compact}
        <Link onClick={() => services.back()} role="button" aria-label="Back to {services.title}" data-testid="services-detail-back">
          <i class="icon icon-back" aria-hidden="true"></i><span class="back-text">{backLabel}</span>
        </Link>
      {/if}
    </NavLeft>
    <NavTitle>{service?.label ?? ''}</NavTitle>
    <NavRight>
      {#if service}
        <Link
          iconOnly
          class="services-more {busy ? 'disabled' : ''}"
          onClick={() => (menuOpen = !busy)}
          role="button"
          aria-haspopup="menu"
          aria-expanded={menuOpen}
          aria-disabled={busy}
          aria-label="More for service"
          data-testid="services-more"
        >
          <Glyph name="ellipsis_circle" size={24} />
        </Link>
      {/if}
    </NavRight>
  </Navbar>

  {#if service}
    {@const cut = middleCut(service.label)}
    {@const autostartAbsent = unsaid(manager, 'autostart', service.autostart !== undefined)}
    {@const restartAbsent = unsaid(manager, 'restart', service.restart !== undefined)}
    {@const descriptionAbsent = unsaid(manager, 'description', true)}
    <div class="detail">
      <header class="head" data-testid="services-detail-head">
        <StateTile tone={toneOf(service.state)} glyph={glyphOf(service.state)} size={44} />
        <div class="who">
          <h2 class="name" title={service.label} data-testid="services-detail-name"><span class="cut-head">{cut.head}</span><span class="cut-tail">{cut.tail}</span></h2>
          <p class="state" aria-live="polite" data-testid="services-detail-state">
            {#if busy}
              <span class="busy"><Preloader size={20} /><span>Waiting for the operating system</span></span>
            {:else}
              <StateWord state={service.state} detail={service.stateDetail} />
            {/if}
          </p>
        </div>
      </header>

      <ActionBar
        disabled={busy}
        actions={[
          isUp(service)
            ? { glyph: 'stop_fill', title: 'Stop', onaction: () => void services.control(service.label, 'stop'), testid: 'services-detail-stop' }
            : { glyph: 'play_fill', title: 'Start', onaction: () => void services.control(service.label, 'start'), testid: 'services-detail-start' },
          { glyph: 'arrow_clockwise', title: 'Restart', onaction: () => void services.control(service.label, 'restart'), testid: 'services-detail-restart' },
          { glyph: 'trash', title: 'Unregister', danger: true, onaction: () => services.askUnregister(service.label), testid: 'services-detail-unregister' }
        ]}
      />

      {#if banner}
        <ErrorBanner {banner} ondismiss={() => services.dismissBanner(service.label)} testid="services-detail-banner" />
      {/if}

      <section aria-labelledby="services-settings-title" data-testid="services-settings">
        <BlockTitle id="services-settings-title">Settings</BlockTitle>
        <List inset strong dividersIos>
          <li>
            <div class="item-content">
              <div class="item-inner setting">
                <span class="key" id="services-autostart-label">Start Automatically</span>
                {#if autostartAbsent}
                  <span class="value" data-testid="services-detail-autostart-value">{autostartAbsent}</span>
                {:else}
                  <label class="toggle {editable('autostart') ? '' : 'disabled'}">
                    <input
                      type="checkbox"
                      checked={service.autostart === true}
                      disabled={!editable('autostart')}
                      aria-labelledby="services-autostart-label"
                      onchange={(event) => void setAutostart(event.currentTarget, service)}
                      data-testid="services-detail-autostart"
                    />
                    <span class="toggle-icon"></span>
                  </label>
                {/if}
              </div>
            </div>
          </li>
          {#if restartAbsent || !editable('restart')}
            <li>
              <div class="item-content">
                <div class="item-inner setting" class:dim={!restartAbsent}>
                  <span class="key">Restart</span>
                  <span class="value" data-testid="services-detail-restart-value"
                    >{restartAbsent ?? (service.restart ? restartLabel(service.restart) : '')}{#if !restartAbsent}<span class="updown"
                        ><Glyph name="chevron_up_chevron_down" size={15} /></span
                      >{/if}</span
                  >
                </div>
              </div>
            </li>
          {:else}
            <ListItem
              link
              noChevron
              title="Restart"
              class="services-restart-value"
              onClick={() => (restartOpen = true)}
              aria-haspopup="menu"
              data-testid="services-detail-restart-policy"
            >
              <span slot="after" class="value" data-testid="services-detail-restart-value"
                >{service.restart ? restartLabel(service.restart) : ''}<span class="updown"><Glyph name="chevron_up_chevron_down" size={15} /></span></span
              >
            </ListItem>
          {/if}
          <li>
            <div class="item-content">
              <div class="item-inner description">
                <div class="description-head">
                  <label class="key" for="services-description">Description</label>
                  {#if services.descriptionDirty && editable('description')}
                    <Link class="save" onClick={() => void services.commitDescription()} role="button" data-testid="services-description-save">Save</Link>
                  {/if}
                </div>
                {#if descriptionAbsent}
                  <span class="text muted">{descriptionAbsent}</span>
                {:else if editable('description')}
                  <textarea
                    id="services-description"
                    class="text"
                    class:editing={services.descDraft !== null}
                    rows="1"
                    placeholder="None"
                    value={descriptionShown}
                    aria-describedby={footer ? 'services-settings-footer' : undefined}
                    aria-invalid={services.descError ? 'true' : undefined}
                    oninput={(event) => services.editDescription(event.currentTarget.value)}
                    onkeydown={onDescriptionKey}
                    onblur={() => void services.commitDescription()}
                    data-testid="services-description"
                  ></textarea>
                {:else}
                  <span class="text muted" id="services-description">{descriptionShown === '' ? 'None' : descriptionShown}</span>
                {/if}
              </div>
            </div>
          </li>
        </List>
        {#if footer}
          <BlockFooter id="services-settings-footer" class={services.descError ? 'error' : ''} data-testid="services-settings-footer">{footer}</BlockFooter>
        {/if}
      </section>

      <section aria-labelledby="services-definition-title" data-testid="services-definition">
        <BlockTitle id="services-definition-title">Definition</BlockTitle>
        <List inset strong dividersIos>
          {#each definition(service) as row (row.key)}
            <li>
              <div class="item-content">
                <div class="item-inner def">
                  <span class="def-key">{row.key}</span>
                  <span class="def-value" class:mono={row.mono} data-testid="services-detail-{row.testid}-value"
                    >{#each row.value.split('\n') as text, i (i)}{#if i > 0}<br />{/if}{#each breakable(text) as part, k (k)}{part}<wbr />{/each}{/each}</span
                  >
                </div>
              </div>
            </li>
          {/each}
        </List>
      </section>
    </div>
  {:else if services.notice}
    <StateMessage icon="question_circle" title="Service Not Found" message={services.notice} testid="services-missing" />
  {:else if services.loaded && services.manager.available && services.all.length > 0}
    <StateMessage icon="gear_alt" title="No Service Selected" message="Choose a service to see it." testid="services-none-selected" />
  {/if}

  <Popover bind:this={menu} containerEl=".services-app" backdrop={false} closeOnEscape class="services-menu" onPopoverClosed={() => (menuOpen = false)} aria-label="More" data-testid="services-menu">
    {#if service}
      <List>
        <ListItem link noChevron title="Restart" onClick={fromMenu(() => void services.control(service.label, 'restart'))} data-testid="services-menu-restart">
          <span slot="after"><Glyph name="arrow_clockwise" size={20} /></span>
        </ListItem>
        <ListItem link noChevron title="Unregister…" class="danger" onClick={fromMenu(() => services.askUnregister(service.label))} data-testid="services-menu-unregister">
          <span slot="after"><Glyph name="trash" size={20} /></span>
        </ListItem>
      </List>
    {/if}
  </Popover>

  <Popover
    bind:this={restartMenu}
    containerEl=".services-app"
    backdrop={false}
    closeOnEscape
    class="services-menu"
    onPopoverClosed={() => (restartOpen = false)}
    aria-label="Restart"
    data-testid="services-restart-menu"
  >
    {#if service}
      <List>
        {#each RESTARTS as restart (restart)}
          <ListItem
            link
            noChevron
            title={restartLabel(restart)}
            aria-current={service.restart === restart ? 'true' : undefined}
            onClick={fromMenu(() => void services.configure(service.label, { restart }))}
            data-testid="services-restart-{restart}"
          >
            <span slot="after">{#if service.restart === restart}<Glyph name="checkmark_alt" size={18} />{/if}</span>
          </ListItem>
        {/each}
      </List>
    {/if}
  </Popover>
</Page>

<style>
  /* card-style panes on the grouped background: the header, the actions, then the Settings and Definition cards */
  .detail {
    padding: 8px 16px 24px;
    display: flex;
    flex-direction: column;
    gap: 24px;
    min-width: 0;
    --f7-block-title-font-size: 13px;
    --f7-block-title-font-weight: 400;
    --f7-block-title-line-height: 18px;
    --f7-block-title-text-color: var(--services-label2);
    --f7-list-item-title-font-size: 17px;
    --f7-list-item-after-font-size: 17px;
    --f7-list-item-min-height: 44px;
  }
  .detail > :global(*) {
    min-width: 0;
  }
  .detail :global(.list),
  .detail :global(.block-title),
  .detail :global(.block-footer) {
    margin-left: 0;
    margin-right: 0;
  }
  .detail :global(.list) {
    margin-top: 0;
    margin-bottom: 0;
  }
  .detail :global(.list.inset) {
    --f7-list-inset-side-margin: 0px;
  }
  /* an inset-grouped section's header, as iOS draws it: Footnote, upper case, secondary, over the row text */
  .detail :global(.block-title) {
    margin: 0 16px 8px;
    text-transform: uppercase;
  }
  .detail :global(.list + .block-footer) {
    margin: 8px 0 0;
  }
  .detail :global(.block-footer.error) {
    color: var(--services-red);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .who {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .name {
    margin: 0;
    font-size: 20px;
    line-height: 24px;
    font-weight: 600;
    display: flex;
    min-width: 0;
    white-space: nowrap;
  }
  /* a long name is cut in the middle, so its ending shows */
  .cut-head {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cut-tail {
    flex: none;
  }
  .state {
    margin: 0;
    font-size: 15px;
    line-height: 19px;
    color: var(--services-label2);
    min-width: 0;
  }
  .busy {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .setting {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 44px;
    box-sizing: border-box;
    padding-top: 6px;
    padding-bottom: 6px;
  }
  .setting.dim .key,
  .setting.dim .value {
    opacity: 0.55;
  }
  .key {
    font-size: 17px;
    color: var(--f7-text-color);
  }
  .value {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    color: var(--services-label2);
    font-size: 17px;
    text-align: right;
  }
  .updown {
    display: inline-flex;
  }
  .description {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 4px;
    padding-top: 10px;
    padding-bottom: 10px;
  }
  .description-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 20px;
  }
  .description-head .key {
    line-height: 20px;
  }
  .description-head :global(.save) {
    font-weight: 600;
    min-height: 44px;
    margin: -11px 0;
  }
  .text {
    font: inherit;
    font-size: 17px;
    line-height: 20px;
    color: var(--services-label2);
    overflow-wrap: anywhere;
    min-width: 0;
  }
  textarea.text {
    display: block;
    width: 100%;
    box-sizing: border-box;
    margin: 0;
    padding: 0;
    border: 0;
    background: none;
    resize: none;
    field-sizing: content;
    height: auto;
    min-height: 20px;
  }
  textarea.text:focus,
  textarea.text.editing {
    color: var(--f7-text-color);
  }
  textarea.text:focus-visible {
    outline: 2px solid var(--f7-theme-color);
    outline-offset: 2px;
    border-radius: 4px;
  }
  textarea.text[aria-invalid='true'] {
    color: var(--services-red);
  }
  .def {
    display: flex;
    align-items: baseline;
    gap: 12px;
    padding-top: 10px;
    padding-bottom: 10px;
    min-height: 44px;
    box-sizing: border-box;
    line-height: 20px;
  }
  .def-key {
    flex: none;
    width: 112px;
    font-size: 17px;
    color: var(--services-label2);
  }
  .def-value {
    flex: 1;
    min-width: 0;
    font-size: 17px;
    overflow-wrap: anywhere;
  }
  .def-value.mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 13px;
    line-height: 16px;
  }
  .back-text {
    max-width: 160px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  :global(.services-app .services-menu) {
    --f7-popover-width: 250px;
  }
  :global(.services-app .services-menu .danger :is(.item-title, .item-after)) {
    color: var(--services-red);
  }
</style>
