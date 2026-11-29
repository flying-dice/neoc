/**
 * Teams key user journeys, end to end: the real shell, the real host, the app's own client in a frame of its window, and
 * its Luau backend, which keeps the channels and their messages and has the Agents app's agents answer a mention. The
 * agent is a fake one started here (e2e/acp-agent.ts), added to the Agents app the way another app's journey adds one:
 * what the person says to it, at the end of what Teams tells it, picks what it does.
 *
 * The channels live on the shared host, so each test starts channels and adds agents of its own, with names no other
 * run has. What a test adds to the host beyond its channels is taken away when it ends, and only that: the agents it
 * added to the Agents app are removed, and the people it invited are deactivated (a member stays in the directory,
 * deactivated, so the messages that name them still do).
 */
import type { FrameLocator, Locator, Page } from '@playwright/test'
import { expect, frameOf, openDesktop, test } from '../../../e2e/fixtures'
import { FakeAgent } from '../../../e2e/acp-agent'

const ID = 'teams'
const frame = (page: Page): FrameLocator => frameOf(page, ID)
const part = (page: Page, name: string): Locator => frame(page).getByTestId(`${ID}-${name}`)
// the kit's text field holds the real input in its shadow tree
const field = (page: Page, name: string): Locator => part(page, name).locator('input')
const composer = (page: Page): Locator => part(page, 'composer-input')
const messages = (page: Page): Locator => part(page, 'messages')
/** A message of the open channel, by what it says. */
const messageSaying = (page: Page, text: string): Locator => frame(page).getByTestId(/^teams-message-\d+$/).filter({ hasText: text })
const failures = (page: Page): Locator => frame(page).getByTestId(/^teams-failure-\d+$/)
const activity = (page: Page): Locator => part(page, 'activity')

let serial = 0
/** A name no other run has: letters, digits and dashes, as a channel's name is. */
const unique = (what: string): string => `${what}-${Date.now().toString(36)}-${++serial}`

const agent = new FakeAgent([
  // it reads a file first, so what it is doing can be seen, then answers in two pieces
  [
    (text) => text.endsWith(' hello'),
    async (turn) => {
      turn.update({ sessionUpdate: 'tool_call', toolCallId: 'read1', title: 'Read notes.md', kind: 'read', status: 'in_progress' })
      await turn.pause(1500)
      turn.update({ sessionUpdate: 'tool_call_update', toolCallId: 'read1', status: 'completed' })
      turn.say('Hi ')
      await turn.pause(300)
      turn.say('**there**')
    }
  ],
  // a long answer, a piece at a time, until it is stopped
  [
    (text) => text.endsWith(' count slowly'),
    async (turn) => {
      for (let i = 1; i <= 60 && !turn.cancelled; i++) {
        turn.say(`${i} `)
        await turn.pause(400)
      }
    }
  ],
  [
    (text) => text.endsWith(' fail'),
    async () => {
      throw { code: -32603, message: 'The model is overloaded.' }
    }
  ],
  [(text) => text.endsWith(' ping'), async (turn) => turn.say('pong')]
])
let endpoint = ''

test.beforeAll(async () => {
  endpoint = await agent.start()
})
test.afterAll(() => agent.stop())
test.afterEach(() => {
  for (const connection of [...agent.connections]) connection.wire.close()
})

// what the running test added to the shared host: the ids of its agents in the Agents app, and of the people it invited
const addedAgents: string[] = []
const invitedPeople: string[] = []
test.afterEach(async ({ page }) => {
  const agents = addedAgents.splice(0)
  const people = invitedPeople.splice(0)
  for (const id of agents) await hostCall(page, 'app.call', { app: 'agents', method: '_remove_agent', args: { agent: id } })
  for (const id of people) await hostCall(page, 'host.members.deactivate', { id })
})

/** The host-management call the shell makes (`window.__vos.host.api`). */
const hostCall = <T>(page: Page, method: string, params: Record<string, unknown>): Promise<T> =>
  page.evaluate(
    ([m, p]) =>
      (window as unknown as { __vos: { host: { api: { call(method: string, params?: unknown): Promise<unknown> } } } }).__vos.host.api.call(m as string, p),
    [method, params] as const
  ) as Promise<T>

/** Invite a person of the test's own to the host: deactivated when the test ends. */
async function invite(page: Page, name: string): Promise<{ member: { id: string; name: string }; code: string }> {
  const invited = await hostCall<{ member: { id: string; name: string }; code: string }>(page, 'host.members.invite', { name })
  invitedPeople.push(invited.member.id)
  return invited
}

/** The person signed in, as the app's page knows them. */
const me = (page: Page): Promise<{ id: string; name: string }> =>
  part(page, 'app').evaluate(() => (globalThis as unknown as { vos: { members: { me(): Promise<{ id: string; name: string }> } } }).vos.members.me())

async function openTeams(page: Page): Promise<void> {
  await openDesktop(page, { open: [ID] })
  await expect(part(page, 'app')).toBeVisible()
  await expect(part(page, 'new')).toBeVisible()
}

/** Start a channel of the test's own, which opens. */
async function newChannel(page: Page, name = unique('team')): Promise<string> {
  await part(page, 'new').click()
  await expect(part(page, 'sheet')).toBeVisible()
  await field(page, 'sheet-name').fill(name)
  await part(page, 'sheet-save').click()
  await expect(part(page, 'sheet')).toHaveCount(0)
  await expect(part(page, 'title')).toHaveText(`#${name}`)
  return name
}

async function say(page: Page, text: string): Promise<void> {
  await composer(page).fill(text)
  await composer(page).press('Enter')
  await expect(composer(page)).toHaveValue('')
}

/** Add an agent of the test's own to the Agents app, at `url`: its member id and name. */
async function addAgent(page: Page, url = endpoint): Promise<{ id: string; member: string; name: string }> {
  const name = unique('Scout')
  const added = await hostCall<{ id: string; name: string }[]>(page, 'app.call', { app: 'agents', method: '_add_agent', args: { kind: 'remote', name, url } })
  const id = added.find((a) => a.name === name)!.id
  addedAgents.push(id)
  return { id, member: `agents:${id}`, name }
}

/** Add an agent to the open channel, from More, as a person does. */
async function addToChannel(page: Page, member: string): Promise<void> {
  await part(page, 'more').click()
  await part(page, 'menu-add-agent').click()
  await expect(part(page, 'details')).toBeVisible()
  await part(page, `details-add-agent-${member}`).click()
  await expect(part(page, `details-agent-${member}`)).toBeVisible()
  await part(page, 'details-back').click()
  await expect(part(page, 'details')).toHaveCount(0)
  await expect(part(page, 'header-agents')).toBeVisible()
}

/** Mention someone by picking them from the list `@` opens, then say the rest. */
async function mention(page: Page, name: string, rest: string): Promise<void> {
  await composer(page).fill('')
  await composer(page).pressSequentially(`@${name}`)
  await expect(part(page, 'mentions')).toBeVisible()
  await expect(part(page, 'mentions')).toContainText(name)
  await composer(page).press('Enter')
  await expect(composer(page)).toHaveValue(`@${name} `)
  await composer(page).pressSequentially(rest)
  await composer(page).press('Enter')
  await expect(composer(page)).toHaveValue('')
}

test.describe('Teams journeys', () => {
  test('TM1: start a channel, refused a name that is not one or is taken, and rename it from More', async ({ page }) => {
    await openTeams(page)
    const name = await newChannel(page)
    await expect(part(page, 'start')).toContainText(`This is the start of #${name}.`)
    await expect(part(page, `channel-${name}`)).toBeVisible()

    // a name is letters, digits and dashes; one another channel has is refused, and the sheet stays
    await part(page, 'new').click()
    await field(page, 'sheet-name').fill('two words')
    await expect(part(page, 'sheet-form')).toHaveJSProperty('footer', 'Use letters, digits and dashes, with no spaces.')
    await expect(part(page, 'sheet-save')).toHaveJSProperty('disabled', true)
    await field(page, 'sheet-name').fill(name.toUpperCase())
    await part(page, 'sheet-save').click()
    await expect(part(page, 'sheet-form')).toHaveJSProperty('footer', `Another channel is called #${name.toUpperCase()}.`)
    // what was typed is not thrown away unasked
    await part(page, 'sheet-cancel').click()
    await part(page, 'sheet-discard-discard').click()
    await expect(part(page, 'sheet')).toHaveCount(0)

    const renamed = `${name}-renamed`
    await part(page, 'more').click()
    await part(page, 'menu-rename').click()
    await expect(field(page, 'sheet-name')).toHaveValue(name)
    await field(page, 'sheet-name').fill(renamed)
    await part(page, 'sheet-save').click()
    await expect(part(page, 'title')).toHaveText(`#${renamed}`)
    await expect(part(page, `channel-${renamed}`)).toBeVisible()
    await expect(part(page, `channel-${name}`)).toHaveCount(0)
  })

  test('TM2: send a message: it shows with my name and the time, and Shift+Enter starts a new line', async ({ page }) => {
    await openTeams(page)
    await newChannel(page)
    const { name } = await me(page)
    await composer(page).fill('Hello, team')
    await composer(page).press('Shift+Enter')
    await composer(page).pressSequentially('second line')
    await expect(composer(page)).toHaveValue('Hello, team\nsecond line')
    await composer(page).press('Enter')
    const said = messageSaying(page, 'Hello, team')
    await expect(said).toBeVisible()
    await expect(said.getByTestId(/-author$/)).toHaveText(name)
    await expect(said.getByTestId(/-time$/)).toHaveText(/^\d\d:\d\d$/)
    await expect(said.getByTestId(/-text$/)).toHaveText('Hello, team\nsecond line')
    // a second message straight after is under the same header
    await say(page, 'And another')
    await expect(messageSaying(page, 'And another').getByTestId(/-author$/)).toHaveCount(0)
  })

  test('TM3: mention a person outside the channel: highlighted, they join it, and their device is told, not mine', async ({ page, browser }) => {
    await openTeams(page)
    const channel = await newChannel(page)
    const owner = await me(page)
    // a second person of this host, on a browser of their own
    const name = unique('Grace')
    const invited = await invite(page, name)
    const theirs = await browser.newContext({ storageState: { cookies: [], origins: [] } })
    const other = await theirs.newPage()
    await other.goto('/')
    await other.getByTestId('pairing-code').fill(invited.code)
    await other.getByTestId('pairing-submit').click()
    await expect(other.getByTestId('dock')).toBeVisible()

    await expect(part(page, 'people').getByRole('button')).toHaveAccessibleName('1 person: Channel Details')
    await mention(page, name, 'can you look?')
    const said = messageSaying(page, 'can you look?')
    await expect(said.locator('.mention')).toHaveText(`@${name}`)
    await expect(part(page, 'people').getByRole('button')).toHaveAccessibleName('2 people: Channel Details')
    await part(page, 'people').click()
    await expect(part(page, `details-person-${invited.member.id}`)).toHaveJSProperty('heading', name)
    await part(page, 'details-back').click()

    // their device shows the banner; mine does not
    const banner = other.getByTestId(/^notification-\d+$/)
    await expect(banner).toHaveCount(1)
    await expect(banner).toContainText(`${owner.name} mentioned you in #${channel}`)
    await expect(banner).toContainText(`@${name} can you look?`)
    await expect(page.getByTestId(/^notification-\d+$/)).toHaveCount(0)
    await theirs.close()
  })

  test('TM4: mention an agent: the line over the composer says what it is doing, its answer streams in as an agent’s, and the line goes', async ({ page }) => {
    await openTeams(page)
    await newChannel(page)
    const scout = await addAgent(page)
    await addToChannel(page, scout.member)
    await mention(page, scout.name, 'hello')
    await expect(activity(page)).toContainText(`${scout.name} is using Read notes.md…`)
    const answer = messageSaying(page, 'Hi there')
    await expect(answer).toBeVisible()
    await expect(answer.getByTestId(/-agent$/)).toHaveText('Agent')
    await expect(answer.getByTestId(/-author$/)).toHaveText(scout.name)
    await expect(answer.locator('strong')).toHaveText('there')
    await expect(activity(page)).toHaveCount(0)
    await expect(answer.getByTestId(/-writing$/)).toHaveCount(0)
  })

  test('TM5: an agent that cannot be reached leaves an error row; Try again works once the agent answers', async ({ page }) => {
    await openTeams(page)
    await newChannel(page)
    const nobody = await addAgent(page, 'ws://127.0.0.1:1/acp')
    await addToChannel(page, nobody.member)
    await mention(page, nobody.name, 'ping')
    await expect(failures(page)).toHaveCount(1)
    await expect(failures(page).first()).toContainText(`${nobody.name} couldn’t answer: The agent could not be reached`)
    // the channel goes on: a message can be sent while the row is there
    await say(page, 'Never mind')
    await expect(messageSaying(page, 'Never mind')).toBeVisible()

    // the agent can be reached now
    await hostCall(page, 'app.call', { app: 'agents', method: '_update_agent', args: { agent: nobody.id, name: nobody.name, url: endpoint } })
    await failures(page).first().getByTestId(/-retry$/).click()
    await expect(messageSaying(page, 'pong')).toBeVisible()
    await expect(failures(page)).toHaveCount(0)

    // an agent that fails its turn says why
    await mention(page, nobody.name, 'fail')
    await expect(failures(page).first()).toContainText('The model is overloaded.')
  })

  test('TM6: the person who started an agent stops it; what it said stays, marked stopped', async ({ page }) => {
    await openTeams(page)
    await newChannel(page)
    const scout = await addAgent(page)
    await addToChannel(page, scout.member)
    await mention(page, scout.name, 'count slowly')
    const answer = messageSaying(page, '1 2')
    await expect(answer).toBeVisible()
    const stop = activity(page).getByTestId(/-stop$/)
    await expect(stop).toBeVisible()
    await stop.click()
    await expect(activity(page)).toHaveCount(0)
    await expect(answer.getByTestId(/-stopped$/)).toHaveText('Stopped')
    const said = await answer.getByTestId(/-text$/).innerText()
    // nothing more comes once it has stopped
    await page.waitForTimeout(1200)
    expect(await answer.getByTestId(/-text$/).innerText()).toBe(said)
  })

  test('TM7: archive a channel: the composer goes, its messages stay readable, and it comes back', async ({ page }) => {
    await openTeams(page)
    const name = await newChannel(page)
    await say(page, 'Before the archive')
    await part(page, 'more').click()
    await part(page, 'menu-archive').click()
    await expect(part(page, 'archived-note')).toContainText('This channel is archived')
    await expect(composer(page)).toHaveCount(0)
    await expect(messageSaying(page, 'Before the archive')).toBeVisible()
    await expect(part(page, 'title-archived')).toBeVisible()
    // in the sidebar it is under Archived
    await expect(part(page, `channel-${name}`)).toHaveCount(0)
    await part(page, 'archived-toggle').click()
    await expect(part(page, 'archived').getByTestId(`teams-channel-${name}`)).toBeVisible()
    await part(page, 'unarchive').click()
    await expect(composer(page)).toBeVisible()
  })

  test('TM8: on a phone, one pane at a time: the channels, a channel with Back, and the channels again', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    await openTeams(page)
    const name = await newChannel(page)
    await expect(part(page, 'back')).toBeVisible()
    await expect(composer(page)).toBeInViewport()
    await expect(part(page, `channel-${name}`)).toBeHidden()
    await say(page, 'From my phone')
    await expect(messageSaying(page, 'From my phone')).toBeVisible()
    await part(page, 'back').click()
    await expect(part(page, `channel-${name}`)).toBeVisible()
    await part(page, `channel-${name}`).click()
    await expect(part(page, 'title')).toHaveText(`#${name}`)
    await expect(messageSaying(page, 'From my phone')).toBeVisible()
    // the mention list opens over the composer, across the whole width
    const name2 = unique('Linus')
    await invite(page, name2)
    await composer(page).pressSequentially(`@${name2}`)
    await expect(part(page, 'mentions')).toContainText(name2)
    const list = (await part(page, 'mentions').boundingBox())!
    const box = (await composer(page).boundingBox())!
    expect(list.width).toBeGreaterThan(box.width)
    expect(list.y + list.height).toBeLessThanOrEqual(box.y)
    await expect(messages(page)).toBeVisible()
  })
})
