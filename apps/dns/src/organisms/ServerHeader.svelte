<!-- @organism ServerHeader — the server at the top of the window: how it is doing, the switch that turns it on and off, and, when it is wanted on and is not answering, why and the button that tries again -->
<script lang="ts">
  type Server = VosApp.Dns.Server
  type Settings = VosApp.Dns.Settings
  import { StateDot } from '@vos/docker'
  import { attentionOf, serverLabel, serverTone } from '../lib/format'

  interface Props {
    server: Server
    settings: Settings
    /** The container is being made, started or removed. */
    working?: boolean
    onenable: (enabled: boolean) => void
    /** Make the container again and start it. */
    onapply: () => void
  }

  let { server, settings, working = false, onenable, onapply }: Props = $props()

  // The switch flips itself when it is tapped. When the change did not happen (the call failed), what it shows is put
  // back to what is so, once the call is over.
  let toggle = $state<HTMLElement & { checked: boolean }>()
  $effect(() => {
    if (toggle && !working) toggle.checked = server.enabled
  })

  const label = $derived(serverLabel(server, settings))
  // while it is being made there is nothing to say of how the last try went
  const attention = $derived(working ? null : attentionOf(server))
</script>

<section class="server" aria-label="Server">
  <h1 class="ios-large-title">DNS Server</h1>
  <!-- the switch that turns the whole view on or off is the first row of its list, as Settings > Wi-Fi -->
  <ui-list variant="inset" label="Server">
    <ui-section>
      <ui-row heading="DNS Server" subheading={working ? 'Working' : label} data-testid="dns-state">
        <!-- no text between the slotted parts: it would stand in for the row's own heading -->
        <span slot="leading"><StateDot tone={working ? 'busy' : serverTone(server)} {label} /></span><span class="end" slot="trailing">
          {#if working}
            <ui-spinner label="Working on the server" data-testid="dns-working"></ui-spinner>
          {/if}
          <ui-toggle
            bind:this={toggle}
            hit
            label="DNS server"
            checked={server.enabled}
            onchange={(e) => {
              // not disabled while the server is made: a disabled switch would drop the focus to the page. A change
              // meanwhile is put back, and the row says it is working.
              if (working) toggle!.checked = !e.detail.checked
              else onenable(e.detail.checked)
            }}
            data-testid="dns-enabled"
          ></ui-toggle>
        </span>
      </ui-row>
    </ui-section>
  </ui-list>
  {#if attention}
    <ui-banner tone="warning" heading={attention.heading} data-testid="dns-attention">
      {attention.message}
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button slot="action" variant="plain" size="small" hit onclick={onapply} data-testid="dns-apply">Retry</ui-button>
    </ui-banner>
  {/if}
</section>

<style>
  .server {
    display: flex;
    flex-direction: column;
    gap: 8px;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding: 28px 0 8px;
    --list-inset: 16px;
  }
  h1 {
    margin: 0;
    padding: 0 16px;
  }
  ui-section {
    margin-bottom: 0;
  }
  .end {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  ui-banner {
    margin-inline: 16px;
  }
</style>
