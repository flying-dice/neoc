<!-- @organism ServiceDetail — one service looked at: how it is doing, the buttons that start, stop, restart and remove it, what the operating system answered when it would not, the settings that can be changed, and what the manager says of it -->
<script lang="ts">
  type Manager = VosApp.Services.Manager
  type Restart = VosApp.Services.Restart
  type Service = VosApp.Services.Service
  import StatusDot from '../atoms/StatusDot.svelte'
  import type { Notice } from '../lib/services.svelte'
  import { isUp, restartLabel, stateLabel, toneOf, unsaid } from '../lib/format'

  interface Props {
    service: Service
    manager: Manager
    /** A call is in flight for it: the operating system may be asking its person. */
    busy?: boolean
    /** What the last change of it ended in, when it did not end well. */
    notice?: Notice | null
    /** Show the way back to the list (a window too narrow for it). */
    back?: boolean
    /** What the list is called, for the way back to it. */
    backLabel?: string
    oncontrol: (action: 'start' | 'stop' | 'restart') => void
    onconfigure: (change: { autostart?: boolean; description?: string; restart?: Restart }) => void
    onremove: () => void
    onback?: () => void
  }

  let { service, manager, busy = false, notice = null, back = false, backLabel = 'Services', oncontrol, onconfigure, onremove, onback }: Props = $props()

  const up = $derived(isUp(service))
  const RESTARTS = (['never', 'on_failure', 'always'] as const).map((value) => ({ value, label: restartLabel(value) }))
  const canChange = (option: string): boolean => manager.configurable.includes(option)

  // the description is typed, then saved: what is typed is the window's until it is
  let typed = $state<string | null>(null)
  const description = $derived(typed ?? service.description ?? '')
  const changed = $derived(typed !== null && typed !== (service.description ?? ''))
  $effect(() => {
    void service.description
    typed = null
  })

  const TITLES: Readonly<Record<string, string>> = {
    denied: 'Permission denied',
    failed: 'It did not work',
    unsupported: 'Not supported here',
    invalid: 'It was refused',
    missing: 'It is gone'
  }
  const valueOf = (e: Event): string => (e.currentTarget as unknown as { value: string }).value

  /** What the manager says of one setting, or why it does not. */
  const said = (value: string | undefined, field: string): string => value ?? unsaid(manager, field)
</script>

<!-- A setting of the definition: its name, and its value after it, wrapping when it is long (a path is) rather than pushing the name out of the row. -->
{#snippet pair(id: string, key: string, value: string)}
  <ui-row data-testid="services-detail-{id}"><span class="pair"><span class="name">{key}</span><span class="value" data-testid="services-detail-{id}-value">{value}</span></span></ui-row>
{/snippet}

<section class="detail" aria-label={service.label}>
  <header class="bar">
    {#if back}
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button variant="plain" bar hit label="Back to {backLabel}" onclick={onback} data-testid="services-detail-back">
        <ui-icon slot="icon" name="chevron.left"></ui-icon>
        {backLabel.length > 16 ? 'Back' : backLabel}
      </ui-button>
    {:else}
      <span></span>
    {/if}
    <div class="heading">
      <h1 data-testid="services-detail-name">{service.label}</h1>
      <p class="status" data-testid="services-detail-state">
        <StatusDot tone={toneOf(service.state)} label={stateLabel(service.state)} />
        <span class="words">{stateLabel(service.state)}{service.stateDetail ? ` · ${service.stateDetail}` : ''}</span>
      </p>
    </div>
    <span></span>
  </header>
  <div class="actions">
    {#if busy}
      <ui-spinner label="Waiting for the operating system" data-testid="services-detail-busy"></ui-spinner>
      <span class="waiting" data-testid="services-detail-waiting">Waiting for the operating system…</span>
    {/if}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="gray" size="small" hit disabled={busy} onclick={() => oncontrol(up ? 'stop' : 'start')} data-testid="services-detail-{up ? 'stop' : 'start'}">
      <ui-icon slot="icon" name={up ? 'stop' : 'play'}></ui-icon>
      {up ? 'Stop' : 'Start'}
    </ui-button>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="gray" size="small" hit disabled={busy} onclick={() => oncontrol('restart')} data-testid="services-detail-restart">Restart</ui-button>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button class="remove" variant="plain" size="small" destructive hit disabled={busy} onclick={onremove} data-testid="services-detail-remove">
      <ui-icon slot="icon" name="trash"></ui-icon>
      Unregister
    </ui-button>
  </div>
  {#if notice}
    <div class="notice">
      <ui-banner tone="error" data-testid="services-detail-notice" data-status={notice.status}>
        <strong>{TITLES[notice.status]}.</strong> {notice.message}
      </ui-banner>
    </div>
  {/if}
  <!-- the pane scrolls and has nothing to focus while a change is in flight (every control is disabled): the keyboard scrolls it; otherwise the controls in it are the stops -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="scroll" tabindex={busy ? 0 : undefined} role="region" aria-label="Details of {service.label}">
    <ui-list variant="inset" label="Settings">
      <ui-section header="Settings" footer={canChange('autostart') ? undefined : 'This service manager does not change these settings.'}>
        <ui-row heading="Start Automatically">
          <ui-toggle
            slot="trailing"
            label="Start Automatically"
            hit
            checked={service.autostart === true}
            disabled={busy || !canChange('autostart') || service.autostart === undefined}
            onchange={(e: Event) => onconfigure({ autostart: (e.currentTarget as unknown as { checked: boolean }).checked })}
            data-testid="services-detail-autostart"
          ></ui-toggle>
        </ui-row>
        <ui-row heading="Restart">
          {#if canChange('restart') && service.restart !== undefined}
            <ui-picker
              slot="trailing"
              variant="bare"
              options={RESTARTS}
              value={service.restart}
              disabled={busy}
              label="Restart"
              hit
              onchange={(e: Event) => onconfigure({ restart: valueOf(e) as Restart })}
              data-testid="services-detail-restart-policy"
            ></ui-picker>
          {:else}
            <span slot="trailing" class="unsaid" data-testid="services-detail-restart-policy">
              {service.restart ? restartLabel(service.restart) : canChange('restart') ? 'Not Available' : 'Not Supported'}
            </span>
          {/if}
        </ui-row>
        <ui-row>
          <span class="key">Description</span>
          {#if canChange('description')}
            <!-- a ui-text-field is a text field (its own role); Svelte cannot see inside it -->
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <ui-text-field
              variant="bare"
              label="Description"
              placeholder="What it is for"
              autocomplete="off"
              maxlength={1000}
              value={description}
              disabled={busy}
              oninput={(e: Event) => (typed = valueOf(e))}
              onchange={() => {
                // leaving the field or Return commits what was typed, as in a Settings field
                if (changed && !busy) onconfigure({ description })
              }}
              onkeydown={(e: KeyboardEvent) => {
                // Escape puts back what the manager has
                if (e.key === 'Escape' && changed && !e.isComposing && !e.defaultPrevented) {
                  e.preventDefault()
                  typed = null
                }
              }}
              data-testid="services-detail-description"
            ></ui-text-field>
            {#if changed}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <ui-button variant="tinted" size="small" hit disabled={busy} onclick={() => onconfigure({ description })} data-testid="services-detail-description-save">Save</ui-button>
            {/if}
          {:else}
            <span class="unsaid" data-testid="services-detail-description">{service.description ?? unsaid(manager, 'description')}</span>
          {/if}
        </ui-row>
      </ui-section>
    </ui-list>
    <ui-list variant="inset" label="Definition">
      <ui-section header="Definition">
        {@render pair('program', 'Program', said(service.program ?? service.commandLine, 'program'))}
        {@render pair('args', 'Arguments', service.args ? (service.args.length > 0 ? service.args.join(' ') : 'None') : unsaid(manager, 'args'))}
        {@render pair('directory', 'Working Directory', said(service.workingDirectory, 'working_directory'))}
        {@render pair(
          'environment',
          'Environment',
          service.environment ? (service.environment.length > 0 ? service.environment.map((v) => `${v.name}=${v.value}`).join(' ') : 'None') : unsaid(manager, 'environment')
        )}
        {@render pair('user', 'Runs As', said(service.user, 'user'))}
        {@render pair('path', 'Defined In', said(service.path, 'path'))}
      </ui-section>
    </ui-list>
  </div>
</section>

<style>
  .detail {
    box-sizing: border-box;
    min-width: 0;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
  }
  .bar {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    /* a bar item draws 4px inside its box: 12 + 4 keeps its text 16 from the edge */
    padding: 0 12px 8px;
  }
  .bar > ui-button:first-child {
    justify-self: start;
  }
  .heading {
    min-width: 0;
    text-align: center;
  }
  h1 {
    margin: 0;
    font: var(--type-headline);
    letter-spacing: var(--tracking-body);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .words {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .status {
    margin: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    font: var(--type-footnote);
    color: var(--label-secondary);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 0 16px 8px;
  }
  .actions :global(.remove) {
    margin-inline-start: auto;
  }
  strong {
    font-weight: 600;
  }
  .waiting {
    font: var(--type-footnote);
    color: var(--label-secondary);
  }
  .notice {
    padding: 0 16px 8px;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    --list-inset: 16px;
  }
  /* the pane is a focus stop of its own: its ring is drawn inside it, the window's edge would cut it */
  .scroll:focus-visible {
    outline: 3px solid var(--focus-ring);
    outline-offset: -3px;
  }
  ui-row {
    --row-gap: 12px;
  }
  /* wide enough for the name in the text size the person chose, so it never runs into its field */
  .key {
    flex: none;
    width: 6em;
  }
  ui-text-field {
    flex: 1;
    min-width: 0;
  }
  .unsaid {
    color: var(--label-secondary);
  }
  .pair {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
  }
  .name {
    flex: none;
  }
  .value {
    min-width: 0;
    text-align: end;
    overflow-wrap: anywhere;
    color: var(--label-secondary);
  }
</style>
