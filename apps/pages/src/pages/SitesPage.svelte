<!-- @page SitesPage — the whole app: the web server at the top, and under it the sites it serves, its settings or its log; or the form that adds or changes a site, in place of all of that, as a sheet; or what to do when Docker cannot be reached; driven by one window's Pages state -->
<script lang="ts">
  import { tick } from 'svelte'
  import { ContainerLog, EngineDown } from '@vos/docker'
  import ServerHeader from '../organisms/ServerHeader.svelte'
  import SettingsForm from '../organisms/SettingsForm.svelte'
  import SiteList from '../organisms/SiteList.svelte'
  import SiteForm from '../molecules/SiteForm.svelte'
  import { machineOf } from '../lib/format'
  import type { Pages, Tab } from '../lib/pages.svelte'

  interface Props {
    /** This window's state; the composition root builds it with the real `api` and `host`, a story with a fake. */
    pages: Pages
    /** The name this window's machine is reached by: what a site's own port is shown and opened at. */
    here?: string
    /** How often the log that is shown is read again while the server runs, in milliseconds. */
    logEvery?: number
  }

  let { pages, here = location.hostname || 'localhost', logEvery = 2000 }: Props = $props()

  const TABS: { value: Tab; label: string }[] = [
    { value: 'sites', label: 'Sites' },
    { value: 'settings', label: 'Settings' },
    { value: 'log', label: 'Log' }
  ]

  const machine = $derived(machineOf(pages.engine.host, here))

  $effect(() => {
    void pages.load()
    return pages.listen()
  })

  // Docker tells the app when the container changes, not when it writes: the log of a running server is read again
  $effect(() => {
    if (!pages.following) return
    const timer = setInterval(() => void pages.refreshLog(), logEvery)
    return () => clearInterval(timer)
  })

  // The focus goes back to what opened the form when it closes (the form puts it in its first field): the site's row,
  // or Add Site. A site that was removed has no row: the focus goes to the one beside it, or to Add Site.
  let list = $state<SiteList | undefined>()
  let back = 'pages-add'
  let opened = false
  $effect(() => {
    const open = pages.editing !== null
    if (opened && !open) {
      const target = back
      void tick().then(() => list?.focusOn(target))
    }
    opened = open
  })

  function add(): void {
    back = 'pages-add'
    pages.startAdding()
  }
  function edit(site: VosApp.Pages.Site): void {
    back = `pages-site-${site.id}`
    pages.startEditing(site)
  }
  async function remove(site: VosApp.Pages.Site): Promise<void> {
    const sites = pages.sites
    const at = sites.findIndex((s) => s.id === site.id)
    const beside = sites[at + 1] ?? sites[at - 1]
    // set before the call: the form closes as it is answered
    back = beside ? `pages-site-${beside.id}` : 'pages-add'
    if (!(await pages.removeSite(site))) back = `pages-site-${site.id}`
  }
  // Save and Revert have nothing left to do once they have been pressed, and go: the focus goes to the field
  let settings = $state<SettingsForm | undefined>()
  async function afterSettings(): Promise<void> {
    await tick()
    const on = document.activeElement
    if (!on || on === document.body) settings?.focusPort()
  }
  const editedSite = $derived(pages.editing?.site == null ? null : (pages.sites.find((s) => s.id === pages.editing?.site) ?? null))
</script>

<main class="app" data-testid="pages-app">
  {#if !pages.loaded}
    <div class="waiting">
      {#if !pages.failure}<ui-spinner size="large" label="Asking Docker" data-testid="pages-loading"></ui-spinner>{/if}
    </div>
  {:else if !pages.engine.reachable}
    <div class="rest">
      <EngineDown
        engine={pages.engine}
        draft={pages.hostDraft}
        ondraft={(address) => (pages.hostDraft = address)}
        onconnect={() => void pages.connect()}
        testid="pages"
      />
    </div>
  {:else if pages.editing}
    <SiteForm
      draft={pages.editing.draft}
      adding={pages.editing.site === null}
      sharedPort={pages.settings.port}
      ready={pages.siteReady}
      refused={pages.refused}
      refusedField={pages.refusedField}
      busy={pages.working}
      ondraft={(change) => pages.editSite(change)}
      onsave={() => void pages.saveSite()}
      oncancel={() => pages.leave()}
      onremove={() => editedSite && void remove(editedSite)}
    />
  {:else}
    <ServerHeader server={pages.server} sites={pages.sites} working={pages.working} onapply={() => void pages.apply()} />
    <div class="tabs">
      <ui-segmented
        block
        hit
        label="What is shown"
        options={TABS}
        value={pages.tab}
        onchange={(e) => void pages.show(e.detail.value as Tab)}
        data-testid="pages-tab"
      ></ui-segmented>
    </div>
    <div class="rest">
      {#if pages.tab === 'sites'}
        <SiteList
          bind:this={list}
          sites={pages.sites}
          settings={pages.settings}
          {machine}
          working={pages.working}
          busy={(site) => pages.busy(site)}
          onadd={add}
          onedit={edit}
          onenable={(site, enabled) => void pages.setSiteEnabled(site, enabled)}
          onopen={(url) => void pages.open(url)}
        />
      {:else if pages.tab === 'settings'}
        <SettingsForm
          bind:this={settings}
          port={pages.portDraft}
          changed={pages.settingsChanged}
          ready={pages.settingsReady}
          refused={pages.portRefused}
          working={pages.working}
          engine={pages.engine}
          server={pages.server}
          hostDraft={pages.hostDraft}
          onport={(typed) => pages.editPort(typed)}
          onsave={() => void pages.saveSettings().then(afterSettings)}
          onreset={() => {
            pages.resetSettings()
            void afterSettings()
          }}
          onhostdraft={(address) => (pages.hostDraft = address)}
          onconnect={() => void pages.connect()}
        />
      {:else}
        <ContainerLog
          absent={pages.server.state === 'absent'}
          none="The server has no container. It writes here once a site is on."
          logs={pages.logs}
          testid="pages"
        />
      {/if}
    </div>
  {/if}
  {#if pages.editing}
    <!-- the form's own question: with something changed, Cancel and Escape ask first (the kit puts the focus back on Cancel) -->
    <ui-action-sheet
      open={pages.leaving}
      anchor="pages-cancel"
      heading="You have unsaved changes."
      options={[
        { value: 'discard', label: 'Discard Changes', destructive: true },
        { value: 'keep', label: 'Keep Editing' }
      ]}
      onchoose={(e: CustomEvent<{ value: string }>) => (e.detail.value === 'discard' ? pages.cancelEditing() : (pages.leaving = false))}
      oncancel={() => (pages.leaving = false)}
      data-testid="pages-discard"
    ></ui-action-sheet>
  {/if}
  <!-- why the last call failed (the backend's own sentence, or the host's), whatever is in front; what the backend refused of what was typed is said at the form -->
  {#if pages.failure}
    <ui-banner tone="error" data-testid="pages-failure">
      {pages.failure}
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button slot="action" variant="plain" size="small" hit onclick={() => void pages.load()} data-testid="pages-retry">Retry</ui-button>
    </ui-banner>
  {/if}
</main>

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--bg-elevated);
    color: var(--label);
    font: var(--type-body);
  }
  .tabs {
    padding: 4px 16px 8px;
  }
  .rest {
    flex: 1;
    min-height: 0;
  }
  .waiting {
    flex: 1;
    display: grid;
    place-items: center;
  }
</style>
