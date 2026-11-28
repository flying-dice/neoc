<!-- @page DnsPage — the whole app: the server and its switch at the top, and under it the names it answers for, its settings or its log; or what to do when Docker cannot be reached; driven by one window's Dns state -->
<script lang="ts">
  import { tick } from 'svelte'
  import { ContainerLog, EngineDown } from '@vos/docker'
  import RecordForm from '../molecules/RecordForm.svelte'
  import RecordList from '../organisms/RecordList.svelte'
  import ServerHeader from '../organisms/ServerHeader.svelte'
  import SettingsForm from '../organisms/SettingsForm.svelte'
  import type { Dns, Tab } from '../lib/dns.svelte'

  interface Props {
    /** This window's state; the composition root builds it with the real `rpc` and `events`, a story with a fake. */
    dns: Dns
    /** How often the log that is shown is read again while the server runs, in milliseconds. */
    logEvery?: number
  }

  let { dns, logEvery = 2000 }: Props = $props()

  const TABS: { value: Tab; label: string }[] = [
    { value: 'records', label: 'Names' },
    { value: 'settings', label: 'Settings' },
    { value: 'log', label: 'Log' }
  ]

  // the focus goes back to Add Name when the form closes (the form puts it in its first field)
  let list = $state<RecordList | undefined>()
  let opened = false
  $effect(() => {
    const open = dns.form
    if (opened && !open) void tick().then(() => list?.focusOn('dns-add'))
    opened = open
  })

  /** Delete a name; the focus goes to Add Name (a neighbour's delete button would be one Return from deleting that too). */
  async function remove(record: VosApp.Dns.Record): Promise<void> {
    const removed = await dns.removeRecord(record)
    await tick()
    list?.focusOn(removed ? 'dns-add' : `dns-record-${record.id}-remove`)
  }

  $effect(() => {
    void dns.load()
    return dns.listen()
  })

  // Docker tells the app when the container changes, not when it writes: the log of a running server is read again
  $effect(() => {
    if (!dns.following) return
    const timer = setInterval(() => void dns.refreshLog(), logEvery)
    return () => clearInterval(timer)
  })
</script>

<main class="app" data-testid="dns-app">
  {#if !dns.loaded}
    <div class="waiting">
      {#if !dns.failure}<ui-spinner size="large" label="Asking Docker" data-testid="dns-loading"></ui-spinner>{/if}
    </div>
  {:else if !dns.engine.reachable}
    <div class="rest">
      <EngineDown
        engine={dns.engine}
        draft={dns.hostDraft}
        ondraft={(address) => (dns.hostDraft = address)}
        onconnect={() => void dns.connect()}
        testid="dns"
      />
    </div>
  {:else if dns.form}
    <RecordForm
      draft={dns.record}
      problems={dns.recordProblems}
      refused={dns.recordRefused}
      busy={dns.working}
      ondraft={(change) => dns.editRecord(change)}
      onadd={() => void dns.addRecord()}
      oncancel={() => dns.cancel()}
    />
  {:else}
    <ServerHeader
      server={dns.server}
      settings={dns.settings}
      working={dns.working}
      onenable={(enabled) => void dns.setEnabled(enabled)}
      onapply={() => void dns.apply()}
    />
    <div class="tabs">
      <ui-segmented
        block
        hit
        label="What is shown"
        options={TABS}
        value={dns.tab}
        onchange={(e) => void dns.show(e.detail.value as Tab)}
        data-testid="dns-tab"
      ></ui-segmented>
    </div>
    <div class="rest">
      {#if dns.tab === 'records'}
        <RecordList
          bind:this={list}
          records={dns.records}
          working={dns.working}
          removing={(record) => dns.removing(record)}
          oncompose={() => dns.compose()}
          onremove={(record) => void remove(record)}
        />
      {:else if dns.tab === 'settings'}
        <SettingsForm
          draft={dns.settingsDraft}
          problems={dns.settingsProblems}
          refused={dns.settingsRefused}
          changed={dns.settingsChanged}
          working={dns.working}
          engine={dns.engine}
          server={dns.server}
          hostDraft={dns.hostDraft}
          ondraft={(change) => dns.editSettings(change)}
          onsave={() => dns.saveSettings()}
          onreset={() => dns.resetSettings()}
          onhostdraft={(address) => (dns.hostDraft = address)}
          onconnect={() => void dns.connect()}
        />
      {:else}
        <ContainerLog
          absent={dns.server.state === 'absent'}
          none="The server has no container. It writes here once it is turned on."
          logs={dns.logs}
          testid="dns"
        />
      {/if}
    </div>
  {/if}
  {#if dns.loaded && dns.engine.reachable && dns.form}
    <!-- the form's own question: with something typed, Cancel and Escape ask first (the kit puts the focus back on Cancel) -->
    <ui-action-sheet
      open={dns.leaving}
      anchor="dns-cancel"
      heading="You have unsaved changes."
      options={[
        { value: 'discard', label: 'Discard Changes', destructive: true },
        { value: 'keep', label: 'Keep Editing' }
      ]}
      onchoose={(e: CustomEvent<{ value: string }>) => (e.detail.value === 'discard' ? dns.close() : (dns.leaving = false))}
      oncancel={() => (dns.leaving = false)}
      data-testid="dns-discard"
    ></ui-action-sheet>
  {/if}
  <!-- why the last call failed (the host's sentence, or Docker's), whatever is in front; what is wrong with something typed is said at its field -->
  {#if dns.failure}
    <ui-banner tone="error" data-testid="dns-failure">{dns.failure}</ui-banner>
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
