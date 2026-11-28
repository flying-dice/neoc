<!-- @organism ContainerInspector — one container looked at: how it is doing, the buttons that start, stop and restart it and that edit, copy and remove it, and its logs (kept scrolled to the newest) or what it was made with (its environment's values hidden until asked for) -->
<script lang="ts">
  type Container = VosApp.Containers.Container
  type Details = VosApp.Containers.Details
  type Logs = VosApp.Containers.Logs
  import { StateDot } from '@vos/docker'
  import type { Action, Tab } from '../lib/containers.svelte'
  import { imageLabel, isUp, portLabel, restartLabel, stateLabel, toneOf } from '../lib/format'

  interface Props {
    container: Container
    /** A call is in flight for it. */
    busy?: boolean
    tab: Tab
    /** Its logs, once they are read. */
    logs: Logs | null
    /** What it was made with, once that is read. */
    details: Details | null
    onact: (action: Exclude<Action, 'remove'>) => void
    ontab: (tab: Tab) => void
    onback: () => void
    /** Change it: the form, filled from it. */
    onedit: () => void
    /** Make a copy of it: the form, filled from it, with another name. */
    onduplicate: () => void
    /** Ask before it is removed. */
    onremove: () => void
  }

  let { container, busy = false, tab, logs, details, onact, ontab, onback, onedit, onduplicate, onremove }: Props = $props()

  const TABS = [
    { value: 'logs', label: 'Logs' },
    { value: 'details', label: 'Details' }
  ]
  const up = $derived(isUp(container))
  // the values of its environment often hold passwords: shown once they are asked for, for this container only
  let revealed = $state<string | null>(null)
  const showing = $derived(revealed === container.id)

  let output = $state<HTMLElement>()
  // New output moves the newest line: keep it in view, unless the person has scrolled up to read. Read before the
  // text changes, so that the answer is about what was on screen.
  let atEnd = true
  $effect.pre(() => {
    void logs
    if (output) atEnd = output.scrollHeight - output.scrollTop - output.clientHeight < 24
  })
  const toNewest = (): void => output?.scrollTo({ top: output.scrollHeight })
  $effect(() => {
    void logs
    if (atEnd) toNewest()
  })
  // the lines change height when the fonts arrive, after the first scroll
  $effect(() => {
    void document.fonts.ready.then(() => atEnd && toNewest())
  })

  /** What the details say before the environment, each under its name; a list of nothing says so. */
  const facts = $derived.by((): [name: string, values: string[], code: boolean][] => {
    if (!details) return []
    const spec = details.spec
    const or = (values: string[], none: string): string[] => (values.length > 0 ? values : [none])
    const when = (value: string, name: string, code = false): [string, string[], boolean][] => (value ? [[name, [value], code]] : [])
    return [
      ['Image', [imageLabel(container.image)], true],
      ['Command', [details.command], true],
      [
        'Ports',
        or([...spec.ports.map(portLabel), ...(spec.publish_all ? ['Every exposed port, on ports Docker chooses'] : [])], 'None published'),
        spec.ports.length > 0
      ],
      ['Restart', [restartLabel(spec)], false],
      ...when(details.health, 'Health'),
      ...when(container.stack && `${container.stack} · ${container.service}`, 'Stack'),
      ['Mounts', or(details.mounts, 'None'), details.mounts.length > 0],
      ['Networks', or(details.networks, 'None'), false]
    ]
  })
  /** What the details say after the environment. */
  const more = $derived.by((): [name: string, values: string[], code: boolean][] => {
    if (!details) return []
    const spec = details.spec
    const when = (value: string, name: string, code = false): [string, string[], boolean][] => (value ? [[name, [value], code]] : [])
    return [
      ['Labels', spec.labels.length > 0 ? spec.labels.map((l) => `${l.name}=${l.value}`) : ['None'], spec.labels.length > 0],
      ...when(spec.working_dir, 'Working Folder', true),
      ...when(spec.user, 'User'),
      ...when(spec.hostname, 'Host Name')
    ]
  })
</script>

<section class="inspector" aria-label={container.name}>
  <header class="bar">
    <div class="lead">
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button variant="plain" bar hit label="Back to the containers" onclick={onback} data-testid="containers-inspector-back">
        <ui-icon slot="icon" name="chevron.left"></ui-icon>
        Containers
      </ui-button>
    </div>
    <div class="heading">
      <h1 data-testid="containers-inspector-name">{container.name}</h1>
      <p class="status" data-testid="containers-inspector-status">
        <StateDot tone={toneOf(container.state)} label={stateLabel(container.state)} />
        {container.status || stateLabel(container.state)}
      </p>
    </div>
    <div class="trail"></div>
  </header>
  <div class="actions">
    {#if busy}
      <ui-spinner label="Working on {container.name}" data-testid="containers-inspector-busy"></ui-spinner>
    {/if}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button
      variant="gray"
      size="small"
      hit
      disabled={busy}
      onclick={() => onact(up ? 'stop' : 'start')}
      data-testid="containers-inspector-{up ? 'stop' : 'start'}"
    >
      <ui-icon slot="icon" name={up ? 'stop' : 'play'}></ui-icon>
      {up ? 'Stop' : 'Start'}
    </ui-button>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="gray" size="small" hit disabled={busy} onclick={() => onact('restart')} data-testid="containers-inspector-restart">
      Restart
    </ui-button>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="gray" size="small" hit disabled={busy} onclick={onedit} data-testid="containers-inspector-edit">
      <ui-icon slot="icon" name="square.and.pencil"></ui-icon>
      Edit
    </ui-button>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="gray" size="small" hit disabled={busy} onclick={onduplicate} data-testid="containers-inspector-duplicate">
      Duplicate
    </ui-button>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button
      class="remove"
      variant="plain"
      size="small"
      destructive
      hit
      disabled={busy}
      onclick={onremove}
      data-testid="containers-inspector-remove"
    >
      <ui-icon slot="icon" name="trash"></ui-icon>
      Remove
    </ui-button>
  </div>
  <div class="tabs">
    <ui-segmented
      label="What to show"
      options={TABS}
      value={tab}
      hit
      onchange={(e) => ontab(e.detail.value as Tab)}
      data-testid="containers-inspector-tab"
    ></ui-segmented>
  </div>
  {#if tab === 'logs'}
    {#if logs === null}
      <div class="waiting"><ui-spinner label="Reading the logs"></ui-spinner></div>
    {:else if logs.text === ''}
      <ui-empty-state icon="doc" heading="No Logs" message="It has written nothing yet." data-testid="containers-no-logs"></ui-empty-state>
    {:else}
      {#if logs.truncated}
        <p class="note" data-testid="containers-logs-truncated">Only the end of the logs is shown.</p>
      {/if}
      <!-- a keyboard reaches the log to scroll it -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <pre class="output" bind:this={output} role="log" tabindex="0" aria-label="Logs of {container.name}" data-testid="containers-logs">{logs.text}</pre>
    {/if}
  {:else if details === null}
    <div class="waiting"><ui-spinner label="Reading the details"></ui-spinner></div>
  {:else}
    <!-- a keyboard reaches the details to scroll them -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="facts" role="region" tabindex="0" aria-label="Details of {container.name}" data-testid="containers-details">
      <ui-list variant="inset" label="Details of {container.name}">
        <ui-section>
          {#each facts as [name, values, code] (name)}
            <ui-row
              ><span class="fact"
                ><span class="key">{name}</span>{#each values as value, i (i)}<span class="value" class:code>{value}</span>{/each}</span
              ></ui-row
            >
          {/each}
          <ui-row data-testid="containers-details-environment"
            ><span class="fact"
              ><span class="key">Environment</span>{#each details.spec.environment as variable, i (i)}<span class="value code"
                  >{variable.name}={#if showing}{variable.value}{:else}<span class="hidden" aria-label="hidden">••••••</span>{/if}</span
                >{:else}<span class="value">None</span>{/each}</span
            >{#if details.spec.environment.length > 0}<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <ui-button
                slot="trailing"
                variant="plain"
                hit
                toggle
                pressed={showing}
                onclick={() => (revealed = showing ? null : container.id)}
                data-testid="containers-details-reveal"
              >
                {showing ? 'Hide Values' : 'Show Values'}
              </ui-button>{/if}</ui-row
          >
          {#each more as [name, values, code] (name)}
            <ui-row
              ><span class="fact"
                ><span class="key">{name}</span>{#each values as value, i (i)}<span class="value" class:code>{value}</span>{/each}</span
              ></ui-row
            >
          {/each}
        </ui-section>
      </ui-list>
    </div>
  {/if}
</section>

<style>
  .inspector {
    box-sizing: border-box;
    min-width: 0;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
  }
  /* the title is centred in the bar, the way back before it */
  .bar {
    display: grid;
    grid-template-columns: minmax(max-content, 1fr) minmax(0, 2fr) minmax(max-content, 1fr);
    align-items: center;
    gap: 8px;
    min-height: 44px;
    /* a bar item draws 4px inside its box: 12 + 4 keeps its text 16 from the edge */
    padding: 0 12px 8px;
  }
  .lead {
    display: flex;
    justify-content: flex-start;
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
  .status {
    margin: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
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
  .tabs {
    padding: 4px 16px 8px;
  }
  .waiting {
    flex: 1;
    display: grid;
    place-items: center;
  }
  .note {
    margin: 0;
    padding: 0 20px 8px;
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
    color: var(--label-secondary);
  }
  /* 20 pt, as an inset list's: more than the window's 18 pt corner, so the log's corners need not follow it (LAYOUT-15) */
  .output {
    flex: 1;
    min-height: 0;
    margin: 0 20px 20px;
    padding: 12px;
    overflow: auto;
    border-radius: var(--radius-md);
    background: var(--bg-secondary);
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
    font-family: var(--font-mono);
    /* A log is lines of output, not a paragraph: a line is not folded (the columns of a timestamp and a message stay
       lined up) and a long one scrolls sideways, so it has no measure to keep (TYPE-36 is for text that wraps). */
    white-space: pre;
    user-select: text;
  }
  .output:focus-visible,
  .facts:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .facts {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    --list-inset: 16px;
    padding-bottom: 16px;
    /* a control the focus scrolls into view keeps its ring inside the box */
    scroll-padding: 16px;
  }
  /* the row's own text is replaced by the name and its values, each value on a line of its own */
  .fact {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .key {
    font: var(--type-body);
    letter-spacing: var(--tracking-body);
    color: var(--label);
  }
  .value {
    font: var(--type-subheadline);
    letter-spacing: var(--tracking-subheadline);
    color: var(--label-secondary);
    overflow-wrap: anywhere;
    user-select: text;
  }
  .value.code {
    font-family: var(--font-mono);
  }
  .hidden {
    color: var(--label-secondary);
  }
</style>
