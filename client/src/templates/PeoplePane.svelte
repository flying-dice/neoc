<!--
  @template PeoplePane — the people and agents who use this host (Settings > People): your profile (name, picture and
  role), a code to add a device of your own, Sign Out, and the list of members, people first and then agents, each with
  their avatar, the owner and you marked, a deactivated person or agent said to be. The owner also invites a person by
  name, gets a new code for a person (an invite runs out after ten minutes) and deactivates and activates people. Only
  what the host allows the person signed in is offered. Deactivate and Sign Out only ask: the page that hosts this pane
  confirms (`members.asked`, `members.leaving`). A code is shown at the top until Done, to be read out or copied; it is
  kept nowhere else. A problem is said above it all, the last list the host gave under it.
  Atoms: Button, Text, TextInput. Molecules: Avatar, ListRow.
  Test ids: `settings-people` (the pane), `settings-people-error`, `settings-people-retry`, `settings-people-code`
  (+ `-value`, `-copy`, `-done`), `settings-people-picture` (+ `-choose`, `-remove`, `-file`), `settings-people-name`,
  `settings-people-role`, `settings-people-add-device`, `settings-people-sign-out`, `settings-person-<id>`
  (+ `-code`, `-deactivate`, `-activate`), `settings-people-invite-name`, `settings-people-invite`,
  `settings-agent-<id>`.
-->
<script lang="ts">
  import { tick } from 'svelte'
  import { PICTURE_TYPES, pictureOf } from '@vos/ui'
  import { Button, Text, TextInput } from '@vos/ui/atoms'
  import { Avatar, ListRow } from '@vos/ui/molecules'
  import { ListSection } from '@vos/ui/organisms'
  import { host } from '../lib/host.svelte'
  import { members, type ShownCode } from '../lib/members.svelte'
  import type { MemberRow } from '../shell/hostApi'

  // the profile as typed: what the host has, until Enter is pressed or the field is left
  let name = $state('')
  let role = $state('')
  $effect(() => {
    name = members.me?.name ?? ''
    role = members.me?.role ?? ''
  })

  function saveName(): void {
    const typed = name.trim()
    if (typed === '' || typed === members.me?.name) name = members.me?.name ?? ''
    else void members.update({ name: typed })
  }

  function saveRole(): void {
    if (role.trim() !== members.me?.role) void members.update({ role: role.trim() })
  }

  let picker: HTMLInputElement | undefined = $state()
  // the file chosen last is not a picture the browser can read
  let unreadable = $state(false)

  /** Keep a small square from the middle of the file chosen as your picture. */
  async function choose(): Promise<void> {
    const file = picker?.files?.[0]
    // the same file can be chosen again
    if (picker) picker.value = ''
    if (!file) return
    let picture: string
    try {
      picture = await pictureOf(file)
    } catch (e) {
      unreadable = true
      console.warn('[vos] the chosen picture could not be read:', e)
      return
    }
    unreadable = false
    await members.update({ avatar: picture })
  }

  let inviting = $state('')
  let busy = $state(false)
  let pane: HTMLElement | undefined = $state()

  /** Put the keys on the code just shown: it is in view, and read out first. */
  async function showCode(): Promise<void> {
    await tick()
    pane?.querySelector<HTMLElement>('[data-testid="settings-people-code"]')?.focus()
  }

  async function invite(): Promise<void> {
    if (busy || inviting.trim() === '') return
    busy = true
    const invited = await members.invite(inviting)
    busy = false
    if (!invited) return
    inviting = ''
    await showCode()
  }

  /** A code for another device of your own, or (the owner) for `person`. */
  async function code(person?: MemberRow): Promise<void> {
    if (await members.newCode(person)) await showCode()
  }

  let copied = $state(false)
  // a page served over plain http has no clipboard: the code is still there to select and copy
  const canCopy = typeof navigator !== 'undefined' && navigator.clipboard !== undefined

  async function copy(shown: ShownCode): Promise<void> {
    try {
      await navigator.clipboard.writeText(shown.code)
      copied = true
    } catch (e) {
      console.warn('[vos] the code could not be copied:', e)
    }
  }

  function done(): void {
    members.shown = null
    copied = false
  }

  const heading = (shown: ShownCode): string =>
    shown.reason === 'invite'
      ? `Invitation for ${shown.name}`
      : shown.reason === 'person'
        ? `New Code for ${shown.name}`
        : 'Code for a New Device'

  const until = (at: number): string => {
    const minutes = Math.max(0, Math.round((at - Date.now()) / 60_000))
    const time = new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
    return `It works once, until ${time} (${minutes} ${minutes === 1 ? 'minute' : 'minutes'}).`
  }

  const instructions = (shown: ShownCode): string =>
    `${
      shown.reason === 'device'
        ? 'Open vos on the new device and enter this code to sign in as you.'
        : `${shown.name} opens vos on their device and enters this code to sign in.`
    } ${until(shown.expiresAt)}`

  /** What is said under a person's name: their role, and whether they are the owner, you, or deactivated. */
  function about(person: MemberRow): string | undefined {
    const parts = person.role === '' ? [] : [person.role]
    if (person.owner && person.role.toLowerCase() !== 'owner') parts.push('Owner')
    if (person.id === members.me?.id) parts.push('You')
    if (person.state === 'deactivated') parts.push('Deactivated')
    return parts.length > 0 ? parts.join(' · ') : undefined
  }

  /**
   * What is said under an agent's name: that it is one, the app that provides it, its role, and whether it is
   * deactivated (a contact the host removed, or an agent its app no longer provides).
   */
  function agentAbout(agent: MemberRow): string {
    const app = agent.provider
      ? (host.apps.find((a) => a.id === agent.provider)?.name ?? agent.provider)
      : null
    const off = agent.state === 'deactivated' ? 'Deactivated' : null
    return ['Agent', app, agent.role, off].filter((p) => p !== null && p !== '').join(' · ')
  }
</script>

<div class="people" data-testid="settings-people" bind:this={pane}>
  {#if members.error}
    <div class="error" role="alert" data-testid="settings-people-error">
      <p>{members.error}</p>
      <Button
        testid="settings-people-retry"
        variant="plain"
        size="small"
        onclick={() => members.load()}>Try Again</Button
      >
    </div>
  {/if}

  {#if members.shown}
    {@const shown = members.shown}
    <div
      class="shown"
      data-testid="settings-people-code"
      role="group"
      aria-label={heading(shown)}
      tabindex="-1"
    >
      <ListSection header={heading(shown)} footer={instructions(shown)}>
        <div class="code-row">
          <span class="code" data-testid="settings-people-code-value">{shown.code}</span>
          <span class="code-actions">
            {#if canCopy}
              <Button
                testid="settings-people-code-copy"
                variant="plain"
                size="small"
                onclick={() => copy(shown)}>{copied ? 'Copied' : 'Copy'}</Button
              >
            {/if}
            <Button testid="settings-people-code-done" variant="plain" size="small" onclick={done}
              >Done</Button
            >
          </span>
        </div>
      </ListSection>
    </div>
  {/if}

  {#if members.loaded && members.me}
    {@const me = members.me}
    <ListSection
      header="Your Profile"
      footer={unreadable
        ? 'That file is not a picture vos can read. Choose a PNG, JPEG, WebP or GIF image.'
        : 'What the people and agents of this host see of you. A square from the middle of your picture is kept; without one, your initials are shown.'}
    >
      <div class="profile" data-testid="settings-people-picture">
        <Avatar name={me.name} avatar={me.avatar} size={64} />
        <span class="picture-actions">
          <Button
            testid="settings-people-picture-choose"
            variant="plain"
            size="small"
            onclick={() => picker?.click()}
            >{me.avatar ? 'Change Picture…' : 'Choose Picture…'}</Button
          >
          {#if me.avatar}
            <Button
              testid="settings-people-picture-remove"
              variant="plain"
              size="small"
              destructive
              onclick={() => members.update({ avatar: null })}>Remove Picture</Button
            >
          {/if}
        </span>
      </div>
      <ListRow testid="settings-people-name-row" title="Name">
        {#snippet trailing()}
          <TextInput
            testid="settings-people-name"
            class="field"
            bind:value={name}
            onchange={saveName}
            onkeydown={(e) => e.key === 'Enter' && saveName()}
            aria-label="Name"
            maxlength={60}
            autocomplete="name"
          />
        {/snippet}
      </ListRow>
      <ListRow testid="settings-people-role-row" title="Role">
        {#snippet trailing()}
          <TextInput
            testid="settings-people-role"
            class="field"
            bind:value={role}
            onchange={saveRole}
            onkeydown={(e) => e.key === 'Enter' && saveRole()}
            aria-label="Role"
            placeholder="None"
            maxlength={200}
            autocomplete="off"
          />
        {/snippet}
      </ListRow>
    </ListSection>
    <input
      bind:this={picker}
      type="file"
      accept={PICTURE_TYPES}
      hidden
      onchange={choose}
      data-testid="settings-people-picture-file"
    />

    <ListSection
      header="Your Devices"
      footer="Add a Device shows a code that signs another device in as you. Sign Out signs this device out; it needs a new code to come back."
    >
      <ListRow
        testid="settings-people-add-device"
        title="Add a Device"
        icon="plus"
        iconColor="var(--ios-green)"
        onclick={() => code()}
      />
      <ListRow
        testid="settings-people-sign-out"
        title="Sign Out"
        icon="lock"
        iconColor="var(--ios-red)"
        onclick={() => (members.leaving = true)}
      />
    </ListSection>

    <ListSection
      header="People"
      footer={members.owner
        ? 'Invite a person by name: they sign in with the code shown, once, within ten minutes. A deactivated person is signed out everywhere and cannot sign in until activated.'
        : undefined}
    >
      {#each members.people as person (person.id)}
        <ListRow testid="settings-person-{person.id}" title={person.name} subtitle={about(person)}>
          {#snippet leading()}
            <Avatar name={person.name} avatar={person.avatar} size={32} />
          {/snippet}
          {#snippet trailing()}
            {#if members.owner && person.id !== me.id}
              {#if person.state === 'active'}
                <Button
                  testid="settings-person-{person.id}-code"
                  variant="plain"
                  size="small"
                  aria-label="New code for {person.name}"
                  onclick={() => code(person)}>New Code</Button
                >
                <Button
                  testid="settings-person-{person.id}-deactivate"
                  variant="plain"
                  size="small"
                  destructive
                  aria-label="Deactivate {person.name}"
                  onclick={() => (members.asked = person)}>Deactivate</Button
                >
              {:else}
                <Button
                  testid="settings-person-{person.id}-activate"
                  variant="plain"
                  size="small"
                  aria-label="Activate {person.name}"
                  onclick={() => members.activate(person)}>Activate</Button
                >
              {/if}
            {/if}
          {/snippet}
        </ListRow>
      {/each}
      {#if members.owner}
        <form
          class="invite"
          onsubmit={(e) => {
            e.preventDefault()
            void invite()
          }}
        >
          <TextInput
            testid="settings-people-invite-name"
            bind:value={inviting}
            placeholder="Name of a person to invite"
            aria-label="Name of a person to invite"
            maxlength={60}
            autocomplete="off"
          />
          <Button
            testid="settings-people-invite"
            type="submit"
            variant="plain"
            size="small"
            disabled={busy || inviting.trim() === ''}>Invite</Button
          >
        </form>
      {/if}
    </ListSection>

    {#if members.agents.length > 0}
      <ListSection
        header="Agents"
        footer="An agent is added and changed in the app that provides it."
      >
        {#each members.agents as agent (agent.id)}
          <ListRow
            testid="settings-agent-{agent.id}"
            title={agent.name}
            subtitle={agentAbout(agent)}
          >
            {#snippet leading()}
              <Avatar name={agent.name} avatar={agent.avatar} agent size={32} />
            {/snippet}
          </ListRow>
        {/each}
      </ListSection>
    {/if}
  {:else if !members.error}
    <div class="loading">
      <Text style="footnote" color="secondary" as="p">Reading the people of this host…</Text>
    </div>
  {/if}
</div>

<style>
  .error {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 4px 12px;
    margin: 0 0 16px;
    /* in line with the text of the rows under it */
    padding: 0 calc(var(--list-inset, 20px) + var(--row-inset));
  }
  .error p {
    margin: 0;
    min-width: 0;
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
    color: var(--ios-red);
    overflow-wrap: anywhere;
  }
  .shown:focus {
    outline: none;
  }
  .shown:focus-visible {
    outline: 3px solid var(--focus-ring);
    outline-offset: 2px;
    border-radius: var(--radius-md);
  }
  .code-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    padding: 14px var(--row-inset);
  }
  .code {
    font: 600 28px/1.2 var(--font-mono);
    letter-spacing: 0.12em;
    color: var(--label);
    /* one press selects the whole code, to copy by hand where there is no clipboard */
    user-select: all;
    -webkit-user-select: all;
  }
  .code-actions,
  .picture-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
  }
  .profile {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px 16px;
    padding: 14px var(--row-inset);
  }
  /* a field at the end of its row, its text against the row's edge as a value is */
  .people :global(.field) {
    text-align: right;
    min-width: 8em;
  }
  .invite {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: var(--row-height);
    padding: 6px var(--row-inset);
  }
  .loading {
    padding: 0 calc(var(--list-inset, 20px) + var(--row-inset));
  }
</style>
