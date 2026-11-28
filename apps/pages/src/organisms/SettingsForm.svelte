<!-- @organism SettingsForm — how the sites are served, as a form of iPadOS is: a row for the port the ones with hostnames share, what is wrong with it in the footer under it, and a Save that cannot be pressed until there is something right to save; under it which Docker the server runs in and what it is made from, with the field that chooses another Docker -->
<script lang="ts">
  type Engine = VosApp.Pages.Engine
  type Server = VosApp.Pages.Server
  import { ConnectionForm } from '@vos/docker'
  import { portProblem } from '../lib/format'

  interface Props {
    /** The shared port as it is typed. */
    port: string
    /** Something is typed and not saved. */
    changed?: boolean
    /** What is typed can be saved: it is a port. */
    ready: boolean
    /** The backend's word on the port that was sent and not saved. */
    refused?: string | null
    /** A change is in flight: the server may be being made again. */
    working?: boolean
    engine: Engine
    server: Server
    /** The address typed for another Docker. */
    hostDraft: string
    onport: (typed: string) => void
    onsave: () => void
    onreset: () => void
    onhostdraft: (address: string) => void
    onconnect: () => void
  }

  let { port, changed = false, ready, refused = null, working = false, engine, server, hostDraft, onport, onsave, onreset, onhostdraft, onconnect }: Props = $props()

  const NOTE =
    'Every site with a hostname answers on this port, told apart by the name it is asked for. Browsers ask on 80: with another, the port is part of the address.'

  // a port is a few digits: what is wrong with it is said as it is typed; then what the backend refused
  const problem = $derived(portProblem(port) ?? refused)
  let field = $state<HTMLElement | undefined>()
  /** Put the focus in the port field: where it goes when Save or Revert has nothing left to do and is gone. */
  export function focusPort(): void {
    field?.shadowRoot?.querySelector('input')?.focus()
  }

  const where = $derived(engine.host === '' ? 'This Machine' : engine.host)
</script>

<section class="settings" aria-label="Settings">
  <form
    class="group"
    novalidate
    onsubmit={(e) => {
      e.preventDefault()
      if (ready && !working) onsave()
    }}
  >
    <ui-list variant="inset" label="How the sites are served">
      <ui-section footer={problem ?? NOTE} footer-tone={problem ? 'error' : 'note'} data-testid="pages-settings-form">
        <ui-row>
          <span class="key">Port for Hostnames</span>
          <ui-text-field
            variant="bare"
            label="Port for hostnames"
            description={problem ?? undefined}
            inputmode="numeric"
            autocomplete="off"
            maxlength={5}
            invalid={problem !== null}
            bind:this={field}
            value={port}
            oninput={(e) => onport((e.currentTarget as unknown as { value: string }).value)}
            data-testid="pages-port"
          ></ui-text-field>
        </ui-row>
      </ui-section>
    </ui-list>
    <div class="buttons">
      {#if changed}
        <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <ui-button variant="plain" hit onclick={onreset} data-testid="pages-settings-reset">Revert</ui-button>
      {/if}
      <ui-button type="submit" hit disabled={!ready} data-testid="pages-settings-save">Save</ui-button>
    </div>
  </form>

  <div class="group docker">
    <ui-list variant="inset" label="Docker">
      <ui-section
        header="Docker"
        footer="The server is nginx, in a container this app makes and keeps. It reads the folders of the sites and changes nothing in them. It is removed when no site is on, and made again when something here changes."
      >
        <ui-row heading="Version" value={engine.reachable ? engine.version : ''} data-testid="pages-engine"></ui-row>
        <ui-row heading="Running On" value={where} data-testid="pages-engine-host"></ui-row>
        <ui-row heading="Image" value={server.image} data-testid="pages-image"></ui-row>
      </ui-section>
    </ui-list>
    <div class="connect">
      <ConnectionForm draft={hostDraft} host={engine.host} ondraft={onhostdraft} {onconnect} testid="pages" />
    </div>
  </div>
</section>

<style>
  .settings {
    box-sizing: border-box;
    height: 100%;
    overflow-y: auto;
    --list-inset: 16px;
    padding: 4px 0 16px;
    /* a control the focus scrolls into view keeps its ring inside the box */
    scroll-padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .buttons,
  .connect {
    padding-inline: 16px;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  ui-row {
    --row-gap: 12px;
  }
  .key {
    flex: none;
    width: 10em;
  }
  ui-text-field {
    flex: 1;
    min-width: 0;
  }
</style>
