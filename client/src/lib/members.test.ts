import { beforeEach, describe, expect, test } from 'bun:test'
import { Members, members as shared } from './members.svelte'
import { Devices } from './devices.svelte'
import { host } from './host.svelte'
import { createFakeHost, FAKE_AGENT, FAKE_CODE, FAKE_OWNER, FAKE_PERSON } from '../shell/fakeHost'
import { HostError } from '../shell/channel'
import type { HostApi } from '../shell/hostApi'

let fake: ReturnType<typeof createFakeHost>
let members: Members
/** What the host answers instead of the fake, per method, while a test says so. */
let failing: Record<string, unknown>

beforeEach(() => {
  fake = createFakeHost()
  failing = {}
  const api: HostApi = {
    onNotification: (listener) => fake.onNotification(listener),
    call: (method, params) =>
      method in failing ? Promise.reject(failing[method]) : fake.call(method, params)
  }
  host.useFake(api)
  members = new Members()
})

const flush = (): Promise<void> => new Promise((r) => setTimeout(r, 0))

describe('who is signed in, and the list', () => {
  test('is what the host says: the person signed in, the people, then the agents', async () => {
    expect(members.loaded).toBe(false)
    await members.load()
    expect(members.loaded).toBe(true)
    expect(members.me?.id).toBe(FAKE_OWNER.id)
    expect(members.owner).toBe(true)
    expect(members.people.map((m) => m.name)).toEqual([FAKE_OWNER.name, FAKE_PERSON.name])
    expect(members.agents.map((m) => m.name)).toEqual([FAKE_AGENT.name])
    expect(members.error).toBeNull()
  })

  test('that could not be read says why, and is not taken for an empty one', async () => {
    failing['host.members.list'] = new HostError(-32000, 'Not connected to vos')
    await members.load()
    expect(members.loaded).toBe(false)
    expect(members.error).toBe('The people of this host could not be read: Not connected to vos')
  })

  test('is read again when the host says a member changed, until it stops listening', async () => {
    await members.load()
    const stop = members.listen()
    fake.members[1]!.name = 'Grace B. Hopper'
    fake.emit('host.members.changed', { id: FAKE_PERSON.id })
    await flush()
    expect(members.byId(FAKE_PERSON.id)?.name).toBe('Grace B. Hopper')
    stop()
    fake.members[1]!.name = 'Someone Else'
    fake.emit('host.members.changed', { id: FAKE_PERSON.id })
    await flush()
    expect(members.byId(FAKE_PERSON.id)?.name).toBe('Grace B. Hopper')
  })
})

describe('your profile', () => {
  test('a new name, role and picture are the host’s, and the picture can be taken away', async () => {
    await members.load()
    const picture = 'data:image/webp;base64,UklGRg=='
    expect(await members.update({ name: 'Ada King', role: 'Mathematician', avatar: picture })).toBe(
      true
    )
    expect(members.me).toMatchObject({ name: 'Ada King', role: 'Mathematician', avatar: picture })
    expect(members.byId(FAKE_OWNER.id)?.name).toBe('Ada King')
    expect(await members.update({ avatar: null })).toBe(true)
    expect(members.me?.avatar).toBeUndefined()
  })

  test('a change the host refuses is said, and changes nothing', async () => {
    await members.load()
    expect(await members.update({ name: '   ' })).toBe(false)
    expect(members.error).toBe('Your profile could not be changed: a name cannot be empty')
    expect(members.me?.name).toBe(FAKE_OWNER.name)
  })
})

describe('codes', () => {
  test('inviting a person lists them and shows the code their first device signs in with', async () => {
    await members.load()
    expect(await members.invite('  Linus  ')).toBe(true)
    expect(members.shown).toMatchObject({ reason: 'invite', name: 'Linus', code: FAKE_CODE })
    expect(members.shown!.expiresAt).toBeGreaterThan(Date.now())
    expect(members.people.map((m) => m.name)).toContain('Linus')
    // people first, still: the agents come after the person just invited
    expect(members.list.at(-1)?.kind).toBe('agent')
  })

  test('the owner gets a new code for a person, and anyone one for a device of their own', async () => {
    await members.load()
    expect(await members.newCode(members.byId(FAKE_PERSON.id))).toBe(true)
    expect(members.shown).toMatchObject({ reason: 'person', name: FAKE_PERSON.name })
    expect(await members.newCode()).toBe(true)
    expect(members.shown).toMatchObject({ reason: 'device', name: FAKE_OWNER.name })
  })

  test('someone who is not the owner cannot invite: the host says so', async () => {
    fake.me = FAKE_PERSON.id
    await members.load()
    expect(members.owner).toBe(false)
    expect(await members.invite('Linus')).toBe(false)
    expect(members.error).toBe('Linus could not be invited: only the owner may do that')
    expect(members.shown).toBeNull()
  })
})

describe('deactivating and activating', () => {
  test('a deactivated person is said to be, and is signed out of their devices', async () => {
    await members.load()
    const grace = members.byId(FAKE_PERSON.id)!
    expect(fake.devices.some((d) => d.member === grace.id)).toBe(true)
    expect(await members.deactivate(grace)).toBe(true)
    expect(members.byId(grace.id)?.state).toBe('deactivated')
    expect(fake.devices.some((d) => d.member === grace.id)).toBe(false)
    expect(await members.activate(members.byId(grace.id)!)).toBe(true)
    expect(members.byId(grace.id)?.state).toBe('active')
  })

  test('the owner cannot deactivate themselves: the host says so', async () => {
    await members.load()
    expect(await members.deactivate(members.me!)).toBe(false)
    expect(members.error).toBe(
      `${FAKE_OWNER.name} could not be deactivated: you cannot deactivate yourself`
    )
  })
})

describe('which devices offer Revoke', () => {
  test('the owner’s: every other device; another person’s: only their own other devices', async () => {
    const devices = new Devices()
    await devices.load()
    // before the host has said who is signed in, none
    expect(devices.list.filter((d) => devices.revocable(d))).toEqual([])
    await shared.load()
    expect(devices.list.filter((d) => devices.revocable(d)).map((d) => d.id)).toEqual(['d2', 'd3'])
    fake.me = FAKE_PERSON.id
    await shared.load()
    expect(devices.list.filter((d) => devices.revocable(d)).map((d) => d.id)).toEqual(['d3'])
  })
})

describe('signing out', () => {
  test('revokes this device and goes back to the pairing screen', async () => {
    await host.signOut()
    expect(fake.devices.map((d) => d.id)).toEqual(['d2', 'd3'])
    expect(host.phase).toBe('unpaired')
  })

  test('that the host refuses stays signed in', async () => {
    failing['host.devices.revoke'] = new HostError(-32000, 'Not connected to vos')
    await expect(host.signOut()).rejects.toThrow('Not connected to vos')
    expect(host.phase).toBe('ready')
  })
})
