<!-- @organism RegisterForm — the next service as it is typed, as a sheet of iPadOS is: Cancel, New Service and Register in its bar, then a row each for its name, the program, the arguments, what it is for, the directory it starts in, whether it starts by itself, what happens when it ends and how long it waits; what the operating system refused in the footer, and the field it is about in red; settings the manager does not keep are said so. Register cannot be pressed until there is something to register, Escape is Cancel, and the first field has the focus when it opens -->
<script lang="ts">
  import { onMount } from 'svelte'
  type Manager = VosApp.Services.Manager
  type Restart = VosApp.Services.Restart
  import type { Draft, Field, Notice } from '../lib/services.svelte'
  import { restartLabel } from '../lib/format'

  interface Props {
    draft: Draft
    manager: Manager
    /** There is something to register: a name and a program. */
    ready: boolean
    /** The service is being registered: the operating system may be asking its person. */
    busy?: boolean
    /** What the last attempt ended in, when it did not end well. */
    notice?: Notice | null
    ondraft: (change: Partial<Draft>) => void
    onregister: () => void
    /** Cancel, or Escape: the page leaves the form, or asks first when something was typed. */
    oncancel: () => void
  }

  let { draft, manager, ready, busy = false, notice = null, ondraft, onregister, oncancel }: Props = $props()

  const keeps = (option: string): boolean => manager.installOptions.includes(option)
  const valueOf = (e: Event): string => (e.currentTarget as unknown as { value: string }).value
  const RESTARTS = [{ value: '', label: 'Default' }, ...(['never', 'on_failure', 'always'] as const).map((value) => ({ value, label: restartLabel(value) }))]
  // what was refused is said under the rows, and the field it is about is red; denied is the operating system's, not a slip of typing
  const wrong = (field: Field): boolean => notice?.field === field
  const hint = (field: Field): string | undefined => (wrong(field) ? notice?.message : undefined)
  const footer = $derived(notice ? notice.message : 'The program must be the absolute path of an executable file. It is registered, not started.')

  // the focus goes into the form when it opens: to its first field, once the kit has drawn it
  let first = $state<(HTMLElement & { updateComplete: Promise<unknown> }) | undefined>()
  onMount(async () => {
    await first?.updateComplete
    first?.shadowRoot?.querySelector('input')?.focus()
  })
</script>

<!-- Escape is Cancel while the focus is in the form (a modal's own Escape, the alert's or the action sheet's, is not in it) -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form
  class="form"
  novalidate
  aria-label="New Service"
  data-testid="services-form-sheet"
  onkeydown={(e) => {
    if (e.key === 'Escape' && !e.isComposing && !e.defaultPrevented) {
      e.preventDefault()
      oncancel()
    }
  }}
  onsubmit={(e) => {
    e.preventDefault()
    if (ready && !busy) onregister()
  }}
>
  <header class="bar">
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button id="services-cancel" variant="plain" bar hit onclick={oncancel} data-testid="services-form-cancel">Cancel</ui-button>
    <h1>New Service</h1>
    <span class="end">
      {#if busy}<ui-spinner label="Registering the service" data-testid="services-form-busy"></ui-spinner>{/if}
      <ui-button type="submit" variant="plain" bar confirm hit disabled={!ready || busy} data-testid="services-form-register">Register</ui-button>
    </span>
  </header>
  <div class="scroll">
    <ui-list variant="inset" label="A new service">
      <ui-section footer={footer} footer-tone={notice ? 'error' : 'note'} data-testid="services-form">
        <ui-row>
          <span class="key">Name</span>
          <ui-text-field bind:this={first} variant="bare" label="Name" placeholder="my-app" autocomplete="off" enterkeyhint="next" invalid={wrong('label')} description={hint('label')} autocapitalize="off" maxlength={200} value={draft.label} oninput={(e: Event) => ondraft({ label: valueOf(e) })} data-testid="services-form-label"></ui-text-field>
        </ui-row>
        <ui-row>
          <span class="key">Program</span>
          <ui-text-field variant="bare" label="Program" placeholder="/usr/local/bin/my-app" autocomplete="off" enterkeyhint="next" invalid={wrong('program')} description={hint('program')} autocapitalize="off" maxlength={4000} value={draft.program} oninput={(e: Event) => ondraft({ program: valueOf(e) })} data-testid="services-form-program"></ui-text-field>
        </ui-row>
        {#if keeps('args')}
          <ui-row>
            <span class="key">Arguments</span>
            <ui-text-area variant="bare" label="Arguments, one a line" placeholder="One a line" invalid={wrong('args')} description={hint('args')} rows={2} value={draft.args} oninput={(e: Event) => ondraft({ args: valueOf(e) })} data-testid="services-form-args"></ui-text-area>
          </ui-row>
        {/if}
        {#if keeps('description')}
          <ui-row>
            <span class="key">Description</span>
            <ui-text-field variant="bare" label="Description" placeholder="What it is for" autocomplete="off" enterkeyhint="next" invalid={wrong('description')} description={hint('description')} maxlength={1000} value={draft.description} oninput={(e: Event) => ondraft({ description: valueOf(e) })} data-testid="services-form-description"></ui-text-field>
          </ui-row>
        {:else}
          <ui-row heading="Description" value="Not Supported" data-testid="services-form-description-unsupported"></ui-row>
        {/if}
        {#if keeps('working_directory')}
          <ui-row>
            <span class="key">Directory</span>
            <ui-text-field variant="bare" label="Working Directory" placeholder="/var/lib/my-app" autocomplete="off" enterkeyhint="next" invalid={wrong('workingDirectory')} description={hint('workingDirectory')} autocapitalize="off" maxlength={4000} value={draft.workingDirectory} oninput={(e: Event) => ondraft({ workingDirectory: valueOf(e) })} data-testid="services-form-directory"></ui-text-field>
          </ui-row>
        {/if}
        {#if keeps('environment')}
          <ui-row>
            <span class="key">Environment</span>
            <ui-text-area variant="bare" label="Environment, NAME=value one a line" placeholder="NAME=value" invalid={wrong('environment')} description={hint('environment')} rows={2} value={draft.environment} oninput={(e: Event) => ondraft({ environment: valueOf(e) })} data-testid="services-form-environment"></ui-text-area>
          </ui-row>
        {:else}
          <ui-row heading="Environment" value="Not Supported" data-testid="services-form-environment-unsupported"></ui-row>
        {/if}
        {#if keeps('autostart')}
          <ui-row heading="Start Automatically">
            <ui-toggle slot="trailing" label="Start Automatically" hit checked={draft.autostart} onchange={(e: Event) => ondraft({ autostart: (e.currentTarget as unknown as { checked: boolean }).checked })} data-testid="services-form-autostart"></ui-toggle>
          </ui-row>
        {/if}
        {#if keeps('restart')}
          <ui-row heading="Restart">
            <ui-picker slot="trailing" variant="bare" options={RESTARTS} value={draft.restart} label="Restart" hit onchange={(e: Event) => ondraft({ restart: valueOf(e) as Restart | '' })} data-testid="services-form-restart"></ui-picker>
          </ui-row>
        {/if}
        {#if keeps('restart_delay_secs')}
          <ui-row>
            <span class="key">Restart Delay</span>
            <ui-text-field variant="bare" label="Restart delay in seconds" placeholder="Seconds" inputmode="numeric" autocomplete="off" enterkeyhint="done" invalid={wrong('restartDelay')} description={hint('restartDelay')} maxlength={5} value={draft.restartDelay} oninput={(e: Event) => ondraft({ restartDelay: valueOf(e) })} data-testid="services-form-restart-delay"></ui-text-field>
          </ui-row>
        {/if}
      </ui-section>
    </ui-list>
  </div>
</form>

<style>
  .form {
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
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 8px;
    /* a bar item draws 4px inside its box: 12 + 4 keeps its text 16 from the edge */
    padding: 0 12px 8px;
    border-bottom: 1px solid var(--separator);
  }
  .bar > ui-button:first-child {
    justify-self: start;
  }
  .end {
    justify-self: end;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  h1 {
    margin: 0;
    min-width: 0;
    font: var(--type-headline);
    letter-spacing: var(--tracking-body);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    /* the rows line up with the rest of the window */
    --list-inset: 16px;
    padding: 16px 0;
    /* a field the focus scrolls into view keeps its ring inside the box */
    scroll-padding: 16px;
  }
  ui-row {
    --row-gap: 12px;
  }
  /* wide enough for the longest name in the text size the person chose, so no name runs into its field */
  .key {
    flex: none;
    width: 7em;
  }
  ui-text-field,
  ui-text-area {
    flex: 1;
    min-width: 0;
  }
</style>
