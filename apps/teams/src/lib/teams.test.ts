import { describe, expect, test } from 'bun:test'
import { createFailingBackend, createFakeBackend } from './fakeApi'
import { ADA, CODER, GENERAL, GRACE, LINUS, MEMBERS, SCRIBE, sample, sampleOptions } from './samples'
import { Teams } from './teams.svelte'

/** A window's state on a fake backend, loaded and listening. */
async function opened(backend = sample({ step: 5 })): Promise<{ teams: Teams; backend: typeof backend }> {
  const teams = new Teams(backend.rpc, backend.events, backend.members)
  teams.listen()
  await teams.load()
  return { teams, backend }
}

/** Wait until `done` says so, or fail. */
async function until(done: () => boolean, what: string): Promise<void> {
  for (let waited = 0; !done(); waited += 5) {
    if (waited > 2000) throw new Error(`never: ${what}`)
    await new Promise((resolve) => setTimeout(resolve, 5))
  }
}

const channel = (teams: Teams, name: string) => [...teams.active, ...teams.archived].find((c) => c.name === name)!

describe('the channels', () => {
  test('by name, the archived apart, each with what you have not read and how often it mentions you', async () => {
    const { teams } = await opened()
    expect(teams.active.map((c) => c.name)).toEqual(['design', 'general'])
    expect(teams.archived.map((c) => c.name)).toEqual(['old-launch'])
    expect(channel(teams, 'design')).toMatchObject({ unread: 2, mentions: 1 })
    expect(channel(teams, 'general')).toMatchObject({ unread: 0, mentions: 0 })
    expect(teams.me).toBe(ADA.id)
  })

  test('opening one shows its messages and reads it; the window leaves the list for it', async () => {
    const { teams } = await opened()
    await teams.select(channel(teams, 'design'))
    expect(teams.browsing).toBe(false)
    expect(teams.messages.map((m) => m.id)).toEqual([20, 21])
    expect(channel(teams, 'design')).toMatchObject({ unread: 0, mentions: 0 })
    teams.back()
    expect(teams.browsing).toBe(true)
  })

  test('a backend that cannot be reached says why', async () => {
    const { teams } = await opened(createFailingBackend('The Teams app is not running.'))
    expect(teams.failure).toBe('The Teams app is not running.')
    expect(teams.loaded).toBe(false)
  })
})

describe('who is in a channel', () => {
  test('its people and agents by name, who can be mentioned (never yourself), and who can be added', async () => {
    const { teams } = await opened()
    await teams.select(channel(teams, 'general'))
    expect(teams.people.map((w) => w.name)).toEqual(['Ada Lovelace', 'Grace Hopper', 'Linus Torvalds'])
    expect(teams.agents.map((w) => w.name)).toEqual(['Coder'])
    const { people, agents, others } = teams.mentionable
    expect(people.map((w) => w.id)).toEqual([GRACE.id])
    expect(agents.map((w) => w.id)).toEqual([CODER.id])
    expect(others.map((w) => w.name)).toEqual(['Alan Turing'])
    expect(teams.addablePeople.map((w) => w.name)).toEqual(['Alan Turing'])
    // only the Agents app's agents, and only those not in the channel: not the host's own agent contact
    expect(teams.addableAgents.map((w) => w.id)).toEqual([SCRIBE.id])
    expect(teams.who('agents:gone')).toMatchObject({ name: 'Unknown member', state: 'unknown' })
    expect(teams.who(LINUS.id).state).toBe('deactivated')
  })
})

describe('talking in a channel', () => {
  test('a message sent shows at once, with who was picked from the list as a mention; the field is ready for the next', async () => {
    const { teams } = await opened()
    await teams.select(channel(teams, 'general'))
    teams.draft = 'Look @Grace Hopper'
    teams.picked = [teams.who(GRACE.id)]
    await teams.send()
    const last = teams.messages.at(-1)!
    expect(last).toMatchObject({ author: ADA.id, text: `Look <@${GRACE.id}>`, mentions: [GRACE.id] })
    expect(teams.draft).toBe('')
    expect(teams.picked).toEqual([])
  })

  test('mentioning an agent: its activity shows, its answer is written as it comes, and the line goes', async () => {
    const { teams } = await opened()
    await teams.select(channel(teams, 'general'))
    teams.draft = '@Coder run the tests'
    await teams.send()
    await until(() => teams.runs.length === 1, 'a run')
    expect(teams.canStop(teams.runs[0]!)).toBe(true)
    await until(() => teams.runs.length === 0, 'the run ends')
    const answer = teams.messages.at(-1)!
    expect(answer).toMatchObject({ author: CODER.id, by: 'agent', text: 'On it. The tests **pass**.' })
    await until(() => teams.messages.at(-1)?.state === 'done', 'the answer is done')
  })

  test('a message posted in another channel is counted there; in the open one it is shown and read', async () => {
    const { teams, backend } = await opened()
    await teams.select(channel(teams, 'general'))
    backend.post(2, GRACE.id, `Ping <@${ADA.id}>`)
    await until(() => channel(teams, 'design').unread === 3, 'counted')
    expect(channel(teams, 'design').mentions).toBe(2)
    backend.post(1, GRACE.id, 'Here too')
    await until(() => teams.messages.at(-1)?.text === 'Here too', 'shown')
    await until(() => channel(teams, 'general').unread === 0, 'read')
  })

  test('only who started a run may stop it, and what was said stays, marked stopped', async () => {
    const { teams, backend } = await opened(sample({ step: 40 }))
    await teams.select(channel(teams, 'general'))
    backend.post(1, GRACE.id, `<@${CODER.id}> go`)
    await until(() => teams.runs.length === 1, 'Grace’s run')
    expect(teams.canStop(teams.runs[0]!)).toBe(false)
    teams.draft = '@Coder hello'
    await until(() => teams.runs.length === 0, 'Grace’s run ends')
    await teams.send()
    await until(() => teams.messages.at(-1)?.state === 'writing', 'writing')
    expect(await teams.stop(teams.runs[0]!)).toBe(true)
    await until(() => teams.messages.at(-1)?.state === 'stopped', 'stopped')
  })

  test('nothing is sent in an archived channel; it is brought back', async () => {
    const { teams } = await opened()
    await teams.select(channel(teams, 'general'))
    await teams.archive(true)
    expect(teams.channel?.archived).toBe(true)
    teams.draft = 'hello?'
    await teams.send()
    expect(teams.draft).toBe('hello?')
    await teams.archive(false)
    expect(teams.channel?.archived).toBe(false)
  })
})

describe('starting and renaming a channel', () => {
  test('a name is letters, digits and dashes that no other channel has; the new channel opens', async () => {
    const { teams } = await opened()
    teams.show('new')
    teams.typeName('two words')
    expect(teams.nameProblem).toBe('Use letters, digits and dashes, with no spaces.')
    expect(teams.ready).toBe(false)
    teams.typeName('General')
    expect(teams.ready).toBe(true)
    await teams.create()
    expect(teams.refused).toBe('Another channel is called #General.')
    expect(teams.sheet).toBe('new')
    teams.typeName('launch')
    await teams.create()
    expect(teams.sheet).toBeNull()
    expect(teams.channel?.name).toBe('launch')
    expect(teams.channel?.people).toEqual([ADA.id])
    teams.show('rename')
    expect(teams.name).toBe('launch')
    teams.typeName('launch-2026')
    await teams.rename()
    expect(teams.channel?.name).toBe('launch-2026')
  })

  test('what is typed is a change leaving would lose: any name for a new channel, a different one for a rename', async () => {
    const { teams } = await opened()
    teams.show('new')
    expect(teams.changed).toBe(false)
    teams.typeName('launch')
    expect(teams.changed).toBe(true)
    teams.dismiss()
    expect(teams.changed).toBe(false)
    await teams.select(channel(teams, 'general'))
    teams.show('rename')
    expect(teams.changed).toBe(false)
    teams.typeName('general-2')
    expect(teams.changed).toBe(true)
    teams.typeName('general')
    expect(teams.changed).toBe(false)
  })

  test('an empty host has no channels, and a channel can be started there', async () => {
    const { teams } = await opened(createFakeBackend({ members: MEMBERS, me: ADA.id }))
    expect(teams.loaded).toBe(true)
    expect(teams.active).toEqual([])
    teams.show('new')
    teams.typeName('general')
    await teams.create()
    expect(teams.channel?.name).toBe('general')
  })
})

describe('a failed run', () => {
  test('Try again asks the agent again, and its answer comes', async () => {
    const { teams } = await opened(sample({ ...sampleOptions(), step: 5 }))
    await teams.select(channel(teams, 'general'))
    const failure = teams.messages.find((m) => m.kind === 'failure')!
    expect(await teams.retry(failure)).toBe(true)
    await until(() => !teams.messages.some((m) => m.kind === 'failure'), 'the error row goes')
    await until(() => teams.messages.at(-1)?.author === CODER.id && teams.runs.length === 0, 'the answer')
    expect(GENERAL.agents).toEqual([CODER.id])
  })
})

test('a read of the members that fails is said, and recorded once: it is not a bus call', async () => {
  const backend = createFakeBackend()
  const warned: unknown[] = []
  const teams = new Teams(backend.rpc, backend.events, {
    ...backend.members,
    list: () => Promise.reject(new Error('The host went away')),
    warn: (message, fields) => void warned.push([message, fields])
  })
  await teams.load()
  expect(teams.failure).toBe('The host went away')
  expect(warned).toEqual([['the members could not be read', { error: 'Error: The host went away' }]])
})
