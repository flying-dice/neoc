<!--
  @page SettingsPage — the settings of this browser and this host, as an iPadOS Settings split view: General (whether
  notifications show as banners, the host's version), Appearance (theme, accent colour, text size, transparency), Features
  (parts of the shell that can be turned on and off: the status bar), People (your profile, the people and agents of
  the host, Sign Out) and Devices (the paired devices, and revoking one). Who is signed in heads the list of panes, and
  opens People. Everything in General, Appearance and Features is the `settings` store, kept in this browser; People
  is the host's (`host.members.*`), kept live as the host says a member changed, and Devices is the host's too
  (`host.devices.*`).

  In a window narrower than the split view allows, the list of panes and the pane are one column at a time: the list
  first, a pane when one is chosen, and Back in the pane's bar. Focus follows (to Back, and back to the pane's row), so
  the keyboard is never left on something that is gone.

  Test ids: `settings` (the page), `settings-pane-<id>` (the list), `settings-nav` (+ `-back`), `settings-banners`,
  `settings-about-host`, `settings-theme` (+ `-light|dark|auto`), `settings-accent-<name>`, `settings-text-size`
  (+ `-value`), `settings-reduce-transparency`, `settings-status-bar`, `settings-profile` (who is signed in), the
  People pane's (see PeoplePane), `settings-person-deactivate-alert` (+ `-action-cancel|deactivate`),
  `settings-sign-out-alert` (+ `-action-cancel|sign-out`), the Devices pane's (see DevicesPane) and
  `settings-device-revoke-alert` (+ `-action-cancel|revoke`).
-->
<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { Toggle, SegmentedControl } from '@vos/ui/atoms'
  import { ListRow, IconSlider, Alert, Avatar } from '@vos/ui/molecules'
  import { ListSection, NavigationBar } from '@vos/ui/organisms'
  import { SplitViewTemplate, ScreenTemplate } from '@vos/ui/templates'
  import ColorSwatch from '../atoms/ColorSwatch.svelte'
  import DevicesPane from '../templates/DevicesPane.svelte'
  import PeoplePane from '../templates/PeoplePane.svelte'
  import { settings, accents, accentColor, TEXT_SCALE, type Theme } from '../lib/settings.svelte'
  import { host } from '../lib/host.svelte'
  import { devices } from '../lib/devices.svelte'
  import { members } from '../lib/members.svelte'
  import { messageOf } from '../shell/errors'
  import {
    settingsNavigation,
    settingsPanes as panes,
    type SettingsPane as Pane
  } from '../lib/settingsPanes.svelte'
  import type { DeviceRow, MemberRow } from '../shell/hostApi'

  const themes: { value: Theme; label: string }[] = [
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
    { value: 'auto', label: 'Auto' }
  ]

  let pane = $state<Pane>('general')
  const current = $derived(panes.find((p) => p.id === pane)!)

  /** The window is too narrow for two columns (the split view says so). */
  let collapsed = $state(false)
  /** In a narrow window: the list of panes is on screen, not a pane. A wide window shows both and ignores this. */
  let browsing = $state(true)

  let page: HTMLElement | undefined = $state()
  /** Move focus to a part of this page, once it is drawn. */
  async function focusPart(testid: string): Promise<void> {
    await tick()
    page?.querySelector<HTMLElement>(`[data-testid="${testid}"]`)?.focus()
  }

  function choose(id: Pane): void {
    pane = id
    browsing = false
    // narrow: the row that was chosen is gone with the list, so the keys go to the way back
    if (collapsed) void focusPart('settings-nav-back')
  }

  // The shell asked for a pane (system search opening "Appearance"), before this page was drawn or while it is open:
  // show it. Where the keyboard goes is the asker's business (it has just moved it to this window).
  $effect(() => {
    const asked = settingsNavigation.asked
    if (asked === null) return
    untrack(() => {
      pane = asked
      browsing = false
      settingsNavigation.done()
    })
  })

  function back(): void {
    browsing = true
    void focusPart(`settings-pane-${pane}`)
  }

  // read again when the connection changes: a host that came back may be a newer one
  const hostVersion = $derived((host.connection, host.session?.host?.hostVersion))

  // who is signed in, and the members, live: read when the page opens, when the connection comes back (a change made
  // while it was away reached nobody) and whenever the host says one changed
  $effect(() => {
    if (host.connection !== 'online') return
    void members.load()
    return members.listen()
  })

  /** Sign this device out: the host revokes it and the shell shows the pairing screen. */
  async function signOut(): Promise<void> {
    try {
      await host.signOut()
    } catch (e) {
      members.error = `This device could not be signed out: ${messageOf(e)}`
    }
  }

  /** Deactivate, then put focus back on the person's row, where Activate now is. */
  async function deactivate(person: MemberRow): Promise<void> {
    await members.deactivate(person)
    await tick()
    if (page?.contains(document.activeElement)) return
    await focusPart(`settings-person-${person.id}-activate`)
  }

  /**
   * Revoke, then put focus where the row was: the next device's Revoke (or the one before), or the list when no other
   * device is left. A device that could not be revoked keeps its row, and the focus the alert gave back to it.
   */
  async function revoke(device: DeviceRow): Promise<void> {
    const revocable = (): DeviceRow[] => devices.list.filter((d) => devices.revocable(d))
    const at = revocable().findIndex((d) => d.id === device.id)
    await devices.revoke(device)
    await tick()
    if (page?.contains(document.activeElement)) return
    const left = revocable()
    const next = left[Math.min(Math.max(at, 0), left.length - 1)]
    await focusPart(next ? `settings-device-${next.id}-revoke` : 'settings-devices')
  }
</script>

<div class="settings" data-testid="settings" bind:this={page}>
  <SplitViewTemplate sidebarWidth={300} compact={browsing ? 'sidebar' : 'detail'} bind:collapsed>
    {#snippet sidebar()}
      <NavigationBar testid="settings-sidebar-nav" title="Settings" large />
      {#if members.me}
        {@const me = members.me}
        <ListSection sidebar>
          <ListRow
            testid="settings-profile"
            title={me.name}
            subtitle={me.role || (me.owner ? 'Owner' : 'Signed in')}
            chevron={collapsed}
            onclick={() => choose('people')}
          >
            {#snippet leading()}
              <Avatar name={me.name} avatar={me.avatar} size={40} />
            {/snippet}
          </ListRow>
        </ListSection>
      {/if}
      <ListSection sidebar>
        {#each panes as p (p.id)}
          <ListRow
            testid="settings-pane-{p.id}"
            title={p.title}
            icon={p.icon}
            iconColor={p.color}
            selected={!collapsed && pane === p.id}
            chevron={collapsed}
            onclick={() => choose(p.id)}
          />
        {/each}
      </ListSection>
    {/snippet}

    {#snippet detail()}
      <ScreenTemplate>
        {#snippet navigationBar()}
          <NavigationBar
            testid="settings-nav"
            title={current.title}
            material
            backLabel={collapsed ? 'Settings' : undefined}
            onback={back}
          />
        {/snippet}

        {#snippet content()}
          <div class="pane">
            {#if pane === 'general'}
              <ListSection
                header="Notifications"
                footer="An app’s notifications appear as banners at the top of the screen. When this is off, they are not shown in this browser, and are not kept for later."
              >
                <ListRow testid="settings-banners-row" title="Show Banners">
                  {#snippet trailing()}
                    <Toggle
                      testid="settings-banners"
                      bind:checked={settings.banners}
                      label="Show Banners"
                    />
                  {/snippet}
                </ListRow>
              </ListSection>
              <ListSection header="About">
                <ListRow
                  testid="settings-about-host"
                  title="Host Version"
                  value={hostVersion ?? 'Not connected'}
                />
              </ListSection>
            {:else if pane === 'appearance'}
              <ListSection header="Theme" footer="Auto follows this device’s light or dark mode.">
                <div class="control">
                  <SegmentedControl
                    testid="settings-theme"
                    label="Theme"
                    bind:value={settings.theme}
                    segments={themes}
                  />
                </div>
              </ListSection>
              <ListSection header="Accent Color">
                <div class="control swatches" role="group" aria-label="Accent color">
                  {#each accents as a (a.id)}
                    <ColorSwatch
                      testid="settings-accent-{a.id}"
                      color={accentColor(a.id)}
                      label={a.name}
                      selected={settings.accent === a.id}
                      onclick={() => (settings.accent = a.id)}
                    />
                  {/each}
                </div>
              </ListSection>
              <ListSection footer="The size of text in vos. Apps choose their own.">
                <ListRow
                  testid="settings-text-size-value"
                  title="Text Size"
                  value="{settings.textScale}%"
                />
                <div class="control">
                  <IconSlider
                    testid="settings-text-size"
                    bind:value={settings.textScale}
                    min={TEXT_SCALE.min}
                    max={TEXT_SCALE.max}
                    step={TEXT_SCALE.step}
                    minIcon="minus"
                    maxIcon="plus"
                    label="Text size, percent"
                  />
                </div>
              </ListSection>
              <ListSection footer="Replaces translucent materials with solid backgrounds.">
                <ListRow testid="settings-reduce-transparency-row" title="Reduce Transparency">
                  {#snippet trailing()}
                    <Toggle
                      testid="settings-reduce-transparency"
                      bind:checked={settings.reduceTransparency}
                      label="Reduce Transparency"
                    />
                  {/snippet}
                </ListRow>
              </ListSection>
            {:else if pane === 'features'}
              <ListSection
                header="Desktop"
                footer="The time, the date and a search button along the top of the desktop. Off, the desktop reaches the top of the screen, and search is on the Home Screen and its keyboard shortcut."
              >
                <ListRow testid="settings-status-bar-row" title="Status Bar">
                  {#snippet trailing()}
                    <Toggle
                      testid="settings-status-bar"
                      bind:checked={settings.statusBar}
                      label="Status Bar"
                    />
                  {/snippet}
                </ListRow>
              </ListSection>
            {:else if pane === 'people'}
              <PeoplePane />
            {:else}
              <DevicesPane />
            {/if}
          </div>
        {/snippet}
      </ScreenTemplate>
    {/snippet}
  </SplitViewTemplate>

  {#if members.asked}
    {@const person = members.asked}
    <Alert
      testid="settings-person-deactivate-alert"
      bind:open={
        () => members.asked !== null,
        (open) => {
          if (!open) members.asked = null
        }
      }
      title="Deactivate {person.name}?"
      message="They are signed out of every device, and cannot sign in until you activate them again."
      actions={[
        { label: 'Cancel', style: 'cancel' },
        { label: 'Deactivate', style: 'destructive', onclick: () => void deactivate(person) }
      ]}
    />
  {/if}

  {#if members.leaving}
    <Alert
      testid="settings-sign-out-alert"
      bind:open={
        () => members.leaving,
        (open) => {
          if (!open) members.leaving = false
        }
      }
      title="Sign Out of vos?"
      message="This device is signed out. To come back it needs a new code: Add a Device on another of your devices, or ask the owner."
      actions={[
        { label: 'Cancel', style: 'cancel' },
        { label: 'Sign Out', style: 'destructive', onclick: () => void signOut() }
      ]}
    />
  {/if}

  {#if devices.asked}
    {@const device = devices.asked}
    <Alert
      testid="settings-device-revoke-alert"
      bind:open={
        () => devices.asked !== null,
        (open) => {
          if (!open) devices.asked = null
        }
      }
      title="Revoke {device.name}?"
      message="It will be signed out of vos and must pair again to come back."
      actions={[
        { label: 'Cancel', style: 'cancel' },
        { label: 'Revoke', style: 'destructive', onclick: () => void revoke(device) }
      ]}
    />
  {/if}
</div>

<style>
  /* the page is its window's content, and what the alert covers */
  .settings {
    position: relative;
    display: flex;
    flex-direction: column;
    min-height: 0;
    height: 100%;
  }
  .pane {
    max-width: 720px;
    margin: 0 auto;
    padding-top: 16px;
  }
  /* a control that takes the width of its section instead of sitting at the end of a row */
  .control {
    display: grid;
    padding: 10px var(--row-inset);
  }
  .swatches {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    padding-block: 14px;
  }
</style>
